//! Text-PDF extraction. Poppler's layout text is in reading order, whereas
//! its bounding boxes can list Arabic words in visual order.
use std::{collections::HashMap, io, path::Path, process::Command, sync::LazyLock};

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use crate::domain::{BookStructure, Heading};

mod contents;

pub struct ExtractedBook {
    pub pages: Vec<String>,
    pub structure: BookStructure,
    /// One-based PDF page numbers for the planner’s contents reference.
    pub contents_pages: Vec<u32>,
}

fn text(path: &Path, mode: &str) -> io::Result<String> {
    let output = Command::new("pdftotext")
        .args(["-enc", "UTF-8", mode])
        .arg(path)
        .arg("-")
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "pdftotext {mode} failed ({})",
            output.status
        )));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

fn logical_text(raw: &str) -> String {
    // Poppler puts the separating space at the start of a nested LTR
    // number/punctuation run. Move it back before dropping its controls.
    static EMBEDDED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\x{202a} +([^\x{202c}\n]+)\x{202c}").unwrap());
    let raw = EMBEDDED.replace_all(raw, "$1 ");
    let mut result = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\u{061c}'
            | '\u{200e}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => {}
            // Restrict compatibility normalization to Arabic presentation forms.
            // Applying it to a whole textbook would turn x² into x2.
            '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' => {
                result.extend(std::iter::once(ch).nfkc())
            }
            _ => result.push(ch),
        }
    }
    normalize_arabic(&result)
}

fn normalize_arabic(text: &str) -> String {
    // In mixed-direction headings Poppler may emit the closing bracket
    // before the section number, or invert both brackets around a phrase.
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:\[[\p{M} \t]*\]|\][ \t]*\[)[ \t]*(\p{Nd}+(?:[-.–]\p{Nd}+)*)").unwrap()
    });
    static SPACING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\[\p{Nd}+(?:[-.–]\p{Nd}+)*\])(\p{Arabic})").unwrap());
    static CHAPTER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(الفصل|الوحدة)\s*\(\s*:\)\s*(\p{Nd}+)").unwrap());
    static PARENS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\)([\p{Arabic}][^()\n]*)\(").unwrap());
    static SQUARE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\]([\p{Arabic}][^\[\]\n]*)\[").unwrap());
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if !trimmed.is_empty()
            && trimmed
                .chars()
                .all(|c| c.is_whitespace() || unicode_normalization::char::is_combining_mark(c))
        {
            continue;
        }
        // Only the unambiguous forms. Plain ال may be a definite article.
        let line = line
            .replace("األ", "الأ")
            .replace("اإل", "الإ")
            .replace("اآل", "الآ");
        let line = NUMBER.replace_all(&line, "[$1]");
        let line = SPACING.replace_all(&line, "$1 $2");
        let line = CHAPTER.replace_all(&line, "$1 ($2): ");
        let line = PARENS.replace_all(&line, "($1)");
        let line = SQUARE.replace_all(&line, "[$1]");
        out.push_str(&line);
    }
    out
}

pub fn extract(path: &Path) -> io::Result<ExtractedBook> {
    let pdf = lopdf::Document::load(path).map_err(io::Error::other)?;
    let count = pdf.get_pages().len();
    let layout = text(path, "-layout")?;
    let pages: Vec<_> = layout.split_terminator('\x0c').map(logical_text).collect();
    if pages.len() != count || !pages.iter().any(|p| p.chars().any(char::is_alphanumeric)) {
        return Err(io::Error::other("Missing readable PDF page text"));
    }
    let (contents, contents_pages) = contents::parse(&pages);
    if let Some(structure) = contents {
        return Ok(ExtractedBook {
            pages,
            structure,
            contents_pages,
        });
    }
    let mut headings = vec![];
    if let Ok(toc) = pdf.get_toc() {
        for entry in toc.toc {
            let title = logical_text(entry.title.trim());
            let page = entry.page as u32;
            if !title.is_empty() && !title.contains('�') && (1..=count as u32).contains(&page) {
                headings.push((entry.level as u32, title, page));
            }
        }
    }
    let structure = if headings.is_empty() {
        detect_headings(&pages, &text(path, "-bbox-layout")?)?
    } else {
        headings.sort_by_key(|h| h.2);
        tree(headings, count as u32)
    };
    Ok(ExtractedBook {
        pages,
        structure,
        contents_pages,
    })
}

// A visual-order line and its logical text have the same characters. Use
// this only to associate sizes, never to construct titles or page text.
fn signature(line: &str) -> Vec<char> {
    let mut chars: Vec<_> = line.chars().filter(|c| !c.is_whitespace()).collect();
    chars.sort_unstable();
    chars
}

/// Infer headings from the two Poppler outputs without doing any I/O.
pub fn detect_headings(pages: &[String], bbox: &str) -> io::Result<BookStructure> {
    static CHAPTER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:الفصل|الوحدة|chapter|unit)\b").unwrap());
    static LESSON: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:الدرس|lesson)\b").unwrap());
    static NUMBER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\p{Nd}+(?:[-.–]\p{Nd}+)+").unwrap());
    // Drop the XHTML doctype and metadata before parsing. No external DTDs.
    let start = bbox
        .find("<doc>")
        .ok_or_else(|| io::Error::other("Missing bbox document"))?;
    let end = bbox
        .rfind("</doc>")
        .filter(|&i| i >= start)
        .ok_or_else(|| io::Error::other("Incomplete bbox document"))?;
    let xml = roxmltree::Document::parse(&bbox[start..end + 6]).map_err(io::Error::other)?;
    let mut lines = vec![];
    let mut sizes = Vec::new();
    for (i, page) in xml
        .descendants()
        .filter(|n| n.has_tag_name("page"))
        .enumerate()
    {
        let Some(content) = pages.get(i) else {
            return Err(io::Error::other("Extra bbox page"));
        };
        let mut heights = HashMap::new();
        for line in page.descendants().filter(|n| n.has_tag_name("line")) {
            let coord = |name| {
                line.attribute(name)
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or_default()
            };
            let height = coord("yMax") - coord("yMin");
            if height <= 0.0 || !height.is_finite() {
                continue;
            }
            let words: String = line
                .children()
                .filter(|n| n.has_tag_name("word"))
                .filter_map(|n| n.text())
                .collect();
            let key = signature(&logical_text(&words));
            if key.iter().any(|c| c.is_alphabetic()) {
                sizes.push(height);
                heights.insert(key, height);
            }
        }
        for line in content.lines().map(str::trim).filter(|s| !s.is_empty()) {
            let height = heights.get(&signature(line)).copied().unwrap_or_default();
            lines.push((i as u32 + 1, line, height));
        }
    }
    sizes.sort_by(f32::total_cmp);
    let body = sizes
        .get(sizes.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(f32::INFINITY);
    let mut entries = vec![];
    for (page, line, height) in lines {
        let title = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.contains('�') || title.chars().count() > 140 {
            continue;
        }
        let level = if CHAPTER.is_match(&title) {
            1
        } else if LESSON.is_match(&title) {
            2
        } else if let Some(prefix) = NUMBER.find(&title) {
            prefix.as_str().matches(['-', '.', '–']).count() as u32 + 1
        } else if title.chars().any(char::is_alphabetic) && height >= body * 1.2 {
            if height >= body * 1.5 { 1 } else { 2 }
        } else {
            continue;
        };
        entries.push((level, title, page));
    }
    Ok(tree(entries, pages.len() as u32))
}

// Close a subtree at the next heading of the same or a higher rank.
// Two headings on one page both retain that page.
fn tree(entries: Vec<(u32, String, u32)>, last: u32) -> BookStructure {
    let mut roots = vec![];
    let mut stack: Vec<(u32, Heading)> = vec![];
    let close = |stack: &mut Vec<(u32, Heading)>, roots: &mut Vec<Heading>, end: u32| {
        let (_, mut heading) = stack.pop().unwrap();
        heading.page_end = end.max(heading.page_start);
        if let Some((_, parent)) = stack.last_mut() {
            parent.children.push(heading);
        } else {
            roots.push(heading);
        }
    };
    for (rank, title, page_start) in entries {
        while stack.last().is_some_and(|(prev, _)| *prev >= rank) {
            close(&mut stack, &mut roots, page_start - 1);
        }
        stack.push((
            rank,
            Heading {
                level: stack.len() as u32 + 1,
                title,
                page_start,
                page_end: last,
                children: vec![],
            },
        ));
    }
    while !stack.is_empty() {
        close(&mut stack, &mut roots, last);
    }
    BookStructure(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_titles_nest_and_preserve_technical_text() {
        let pages = [
            "Chapter 1\nLesson 1\n1-2 Title\n1-2-1 Detail",
            "الفصل الثاني\nالدرس الأول\n١-٢ العنوان",
            "Unit 3\nLesson 3",
        ]
        .map(str::to_owned);
        let headings = detect_headings(&pages, "<doc><page/><page/><page/></doc>")
            .unwrap()
            .0;
        assert_eq!(headings.len(), 3);
        assert_eq!(headings[0].children[1].children[0].level, 3);
        assert_eq!(headings[1].children[1].title, "١-٢ العنوان");
        assert_eq!(headings[2].page_end, 3);
        assert_eq!(
            logical_text("\u{202b}ﺍﻟﻔﺼﻞ\u{202c} x² 12.5"),
            "الفصل x² 12.5"
        );
    }

    #[test]
    fn arabic_normalization_keeps_ambiguous_letters_and_equations() {
        let raw =
            "األعداد اإلحصاء اآلن المعادالت\nُ ّ  ِ\nالدرس []1-1 )التخمين( ][ ٢-١\n10⁶ (x+1) [1-2]";
        assert_eq!(
            logical_text(raw),
            "الأعداد الإحصاء الآن المعادالت\nالدرس [1-1] (التخمين) [٢-١]\n10⁶ (x+1) [1-2]"
        );
        let pages = ["Chapter �\nLesson �".into()];
        assert!(
            detect_headings(&pages, "<doc><page/></doc>")
                .unwrap()
                .0
                .is_empty()
        );
    }

    #[test]
    fn font_height_detects_unnumbered_titles() {
        let pages = ["Introduction\nDetails\nBody\nMore\nLast".into()];
        let bbox = r#"<doc><page>
        <line yMin="0" yMax="22"><word>Introduction</word></line>
        <line yMin="25" yMax="39"><word>Details</word></line>
        <line yMin="42" yMax="52"><word>Body</word></line>
        <line yMin="60" yMax="70"><word>More</word></line>
        <line yMin="80" yMax="90"><word>Last</word></line>
        </page></doc>"#;
        let headings = detect_headings(&pages, bbox).unwrap().0;
        assert_eq!(headings.len(), 1);
        assert_eq!(headings[0].children[0].title, "Details");
    }
}
