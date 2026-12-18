//! Parse the printed table of contents in reading order. Page numbers
//! and lesson labels can appear on either side of the dotted leader.
use std::sync::LazyLock;

use regex::Regex;

use crate::domain::{BookStructure, Heading};

static CONTENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(?:المحتوى|المحتويات|الفهرس|(?:table of )?contents)(?: (?:المحتوى|المحتويات|الفهرس|contents))?[:：]?$").unwrap()
});
static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:الفصل|الوحدة|chapter|unit)\b|(?:الفصل|الوحدة) *\(\p{Nd}+\):?").unwrap()
});
static LESSON: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b(?:الدرس|lesson)\b(?: *(?:\[\s*\p{Nd}+(?:[-.–]\p{Nd}+)*\s*\]|\p{Nd}+(?:[-.–]\p{Nd}+)*))?").unwrap()
});
static LEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[.·…] *){3,}|…+").unwrap());
static PAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Nd}+)(?: +|$)|(?: +|^)(\p{Nd}+)$").unwrap());

fn compact(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn digits(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            '٠'..='٩' => (b'0' + (c as u32 - '٠' as u32) as u8) as char,
            '۰'..='۹' => (b'0' + (c as u32 - '۰' as u32) as u8) as char,
            _ => c,
        })
        .collect()
}

fn row(line: &str) -> (String, Option<u32>) {
    if !LEADER.is_match(line) {
        return (line.to_owned(), None);
    }
    let line = compact(&LEADER.replace_all(line, " "));
    let Some(number) = PAGE.find(&line) else {
        return (line, None);
    };
    let page = digits(number.as_str().trim()).parse().ok();
    let title = line[..number.start()].to_owned() + &line[number.end()..];
    (title, page)
}

fn chapter_title(line: &str) -> Option<String> {
    static REVIEW: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:chapter|unit) (?:test|review|exercises|quiz)\b").unwrap()
    });
    if REVIEW.is_match(line) {
        return None;
    }
    let label = CHAPTER.find(line)?;
    if label.start() == 0 {
        return Some(line.to_owned());
    }
    // A bilingual RTL header may read "Page English Arabic Chapter (n)".
    let before = line[..label.start()].trim_start_matches("الصفحة").trim();
    let arabic = before.find(|c: char| ('\u{0600}'..='\u{06ff}').contains(&c));
    Some(compact(&format!(
        "{} {}",
        &line[label.start()..],
        &before[arabic.unwrap_or(before.len())..]
    )))
}

fn lesson_title(line: &str) -> Option<(String, String)> {
    let label = LESSON.find(line)?;
    let title = compact(&format!(
        "{} {}",
        &line[..label.start()],
        &line[label.end()..]
    ));
    Some((
        format!("{} {}", label.as_str(), title).trim().to_owned(),
        title,
    ))
}

fn search_text(s: &str) -> String {
    digits(s)
        .chars()
        .filter(|c| {
            c.is_alphanumeric() && *c != 'ـ' && !unicode_normalization::char::is_combining_mark(*c)
        })
        .flat_map(char::to_lowercase)
        .collect()
}

// Vote for a single print-to-PDF offset. Repeated mentions on contents
// pages and ambiguous matches should not move the whole book.
fn offset(pages: &[String], last_contents: u32, lessons: &[(u32, String)]) -> i32 {
    let mut scores = [0usize; 7];
    for (printed, title) in lessons {
        let title = search_text(title);
        if title.is_empty() {
            continue;
        }
        for delta in -3..=3 {
            let Some(page) = printed
                .checked_add_signed(delta)
                .filter(|p| *p > last_contents)
            else {
                continue;
            };
            if let Some(text) = pages.get(page as usize - 1) {
                let header = text
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .take(10)
                    .collect::<String>();
                if search_text(&header).contains(&title) {
                    scores[(delta + 3) as usize] += 1;
                }
            }
        }
    }
    let best = *scores.iter().max().unwrap();
    if scores.iter().filter(|&&s| s == best).count() != 1 {
        return 0;
    }
    scores.iter().position(|&s| s == best).unwrap() as i32 - 3
}

fn heading(level: u32, title: String, page_start: u32) -> Heading {
    Heading {
        level,
        title,
        page_start,
        page_end: page_start,
        children: vec![],
    }
}

fn parse_rows(lines: &[String], pages: &[String], last_contents: u32) -> Option<BookStructure> {
    let mut chapters: Vec<Heading> = vec![];
    let mut lessons = vec![];
    let mut wrapped = None;
    let mut previous = 0;
    for line in lines {
        if line.contains('�') {
            wrapped = None;
            continue;
        }
        let (mut title, page) = row(line);
        if let Some(chapter) = chapter_title(&title) {
            wrapped = None;
            chapters.push(heading(1, chapter, page.unwrap_or(0)));
            continue;
        }
        let Some(chapter) = chapters.last_mut() else {
            continue;
        };
        let Some(page) = page else {
            if LESSON.is_match(&title) {
                wrapped = Some(title);
            }
            continue;
        };
        if page == 0 || page < previous {
            return None;
        }
        previous = page;
        // In unnumbered chapter headers the first row is often a pre-test.
        if chapter.page_start == 0 {
            chapter.page_start = page;
        }
        if let Some(first) = wrapped.take()
            && !LESSON.is_match(&title)
        {
            title = format!("{first} {title}");
        }
        // Chapter tests and exercise sections close a lesson but are not lessons.
        if let Some(last) = chapter.children.last_mut()
            && last.page_end == 0
        {
            last.page_end = last.page_start.max(page - 1);
        }
        if let Some((label, body)) = lesson_title(&title) {
            lessons.push((page, body));
            let mut lesson = heading(2, label, page);
            lesson.page_end = 0;
            chapter.children.push(lesson);
        }
    }
    if lessons.is_empty() {
        return None;
    }
    let delta = offset(pages, last_contents, &lessons);
    let mut end = pages.len() as u32;
    for chapter in chapters.iter_mut().rev() {
        if chapter.page_start == 0 || chapter.children.is_empty() {
            return None;
        }
        chapter.page_start = chapter.page_start.checked_add_signed(delta)?;
        chapter.page_end = end;
        if chapter.page_start <= last_contents || chapter.page_start > end {
            return None;
        }
        for lesson in &mut chapter.children {
            lesson.page_start = lesson.page_start.checked_add_signed(delta)?;
            lesson.page_end = if lesson.page_end == 0 {
                end
            } else {
                lesson.page_end.checked_add_signed(delta)?
            };
            if lesson.page_start < chapter.page_start || lesson.page_end > end {
                return None;
            }
        }
        end = chapter.page_start - 1;
    }
    Some(BookStructure(chapters))
}

pub(super) fn parse(pages: &[String]) -> (Option<BookStructure>, Vec<u32>) {
    let mut reference = Vec::new();
    let front: Vec<Vec<_>> = pages
        .iter()
        .take(12)
        .map(|p| p.lines().map(compact).filter(|l| !l.is_empty()).collect())
        .collect();
    for (start, first) in front.iter().enumerate() {
        if !first.iter().any(|line| CONTENTS.is_match(line)) {
            continue;
        }
        let mut end = start;
        while let Some(next) = front.get(end + 1) {
            if !next.iter().any(|line| {
                LEADER.is_match(line) && (LESSON.is_match(line) || CHAPTER.is_match(line))
            }) {
                break;
            }
            end += 1;
        }
        let lines = front[start..=end].concat();
        let numbers = (start as u32 + 1..=end as u32 + 1).collect();
        if let Some(tree) = parse_rows(&lines, pages, end as u32 + 1) {
            return (Some(tree), numbers);
        }
        // Even an unfamiliar layout is useful to the planner for checking titles.
        if reference.is_empty() && lines.iter().any(|l| LEADER.is_match(l)) {
            reference = numbers;
        }
    }
    (None, reference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::logical_text;

    #[test]
    fn rtl_columns_continuation_and_wrapped_lesson() {
        let mut pages = vec![String::new(); 14];
        pages[0] = logical_text(
            "المحتوى Contents\nالصفحة Shapes األشكال الفصل (:)١\n٣ .... اختبار قبلي\n٤ المثلثات .... الدرس []١-١\n٧ ... اختبار الفصل",
        );
        pages[1] = logical_text(
            "الوحدة الثانية\n٨ .... اختبار قبلي\nالدرس [ ]٢-١القياس في\n٩ الحديقة ....\n١٢ .... الدرس []٢-٢ المقارنة",
        );
        pages[3] = "المُثَلَّثَات".into();
        let (book, indices) = parse(&pages);
        let book = book.unwrap();
        assert_eq!(indices, [1, 2]);
        assert_eq!(book.0.len(), 2);
        let first = &book.0[0];
        assert_eq!(first.title, "الفصل (١): الأشكال");
        assert_eq!((first.page_start, first.page_end), (3, 7));
        assert_eq!(first.children[0].title, "الدرس [١-١] المثلثات");
        assert_eq!(
            (first.children[0].page_start, first.children[0].page_end),
            (4, 6)
        );
        let second = &book.0[1];
        assert_eq!(second.children[0].title, "الدرس [٢-١] القياس في الحديقة");
        assert_eq!(second.children[0].page_end, 11);
        assert_eq!(second.children[1].page_end, 14);
    }

    #[test]
    fn applies_printed_page_offsets_in_both_directions() {
        for delta in -3..=3 {
            let mut pages = vec![String::new(); 20];
            pages[0]="Table of Contents\nUnit 1 Shapes ... 5\nLesson 1 Squares .... 6\nLesson 2 Circles .... 9\nChapter Test .... 11\nChapter 2 Colour ... 12\nLesson 1 Red .... 13".into();
            for (page, text) in [(6, "Squares"), (9, "CIRCLES"), (13, "Red")] {
                pages[(page + delta - 1) as usize] = text.into();
            }
            let book = parse(&pages).0.unwrap();
            assert_eq!(book.0.len(), 2);
            let first = &book.0[0];
            assert_eq!(first.page_start, 5u32.checked_add_signed(delta).unwrap());
            assert_eq!(first.page_end, 11u32.checked_add_signed(delta).unwrap());
            assert_eq!(
                first.children[0].page_start,
                6u32.checked_add_signed(delta).unwrap()
            );
            assert_eq!(
                first.children[1].page_end,
                10u32.checked_add_signed(delta).unwrap()
            );
            assert_eq!(book.0[1].children[0].page_end, 20);
        }
    }

    #[test]
    fn rejects_noise_out_of_range_or_late_contents() {
        let mut pages = vec![String::new(); 18];
        for line in [
            "Contents\nChapter 1\nExercise ..... 4",
            "الفهرس\nالفصل الأول\nالدرس [١-١] ... ٩٩",
            "Contents\nChapter 1 ... 3\nLesson 1 � ... 4",
        ] {
            pages[0] = line.into();
            assert_eq!(parse(&pages), (None, vec![1]));
        }
        pages[0].clear();
        pages[12] = "Contents\nChapter 1 ... 15\nLesson 1 Sample ... 16".into();
        assert_eq!(parse(&pages), (None, vec![]));
    }
}
