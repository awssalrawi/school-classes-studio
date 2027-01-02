//! Offline HTML renderer shared by the scheduler and the preview CLI.
//! Template code is repository-owned. Page content is untrusted data.
use crate::pages::Page;
use minijinja::{AutoEscape, Environment, Value as Html, context};
use regex::Regex;
use serde_json::{Value, json};
use std::{fs, io, path::Path, sync::LazyLock};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn rich(text: &str) -> Html {
    static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*([^*\n]+)\*\*").unwrap());
    Html::from_safe_string(
        BOLD.replace_all(&escape(text), "<strong>$1</strong>")
            .into_owned(),
    )
}

// Rebuild a static drawing from a small SVG vocabulary. Never forward raw
// XML, styles, embedded HTML, external resources or animation/event handlers.
fn drawing(node: roxmltree::Node<'_, '_>, out: &mut String) {
    if node.is_text() {
        out.push_str(&escape(node.text().unwrap_or("")));
        return;
    }
    let name = node.tag_name().name();
    if !matches!(
        name,
        "svg"
            | "g"
            | "path"
            | "line"
            | "rect"
            | "circle"
            | "ellipse"
            | "polygon"
            | "polyline"
            | "text"
            | "tspan"
            | "title"
            | "desc"
            | "defs"
            | "marker"
            | "use"
            | "linearGradient"
            | "radialGradient"
            | "stop"
            | "clipPath"
            | "pattern"
    ) {
        return;
    }
    out.push('<');
    out.push_str(name);
    for attr in node.attributes() {
        let key = attr.name();
        let value = attr.value().trim();
        if !matches!(
            key,
            "viewBox"
                | "preserveAspectRatio"
                | "id"
                | "x"
                | "y"
                | "x1"
                | "y1"
                | "x2"
                | "y2"
                | "r"
                | "rx"
                | "ry"
                | "cx"
                | "cy"
                | "dx"
                | "dy"
                | "d"
                | "points"
                | "width"
                | "height"
                | "transform"
                | "fill"
                | "fill-rule"
                | "fill-opacity"
                | "opacity"
                | "stroke"
                | "stroke-width"
                | "stroke-opacity"
                | "stroke-linecap"
                | "stroke-linejoin"
                | "stroke-dasharray"
                | "font-size"
                | "font-weight"
                | "font-family"
                | "text-anchor"
                | "direction"
                | "unicode-bidi"
                | "dominant-baseline"
                | "markerWidth"
                | "markerHeight"
                | "orient"
                | "refX"
                | "refY"
                | "marker-end"
                | "marker-start"
                | "markerUnits"
                | "clip-path"
                | "offset"
                | "stop-color"
                | "stop-opacity"
                | "href"
        ) {
            continue;
        }
        if key == "href" && !value.starts_with('#') {
            continue;
        }
        if value.contains(['\\', ';']) || value.contains("/*") {
            continue;
        }
        if value.to_ascii_lowercase().contains("url")
            && !(value.starts_with("url(#")
                && value.ends_with(')')
                && !value[5..value.len() - 1].contains(['(', ')']))
        {
            continue;
        }
        out.push_str(&format!(" {key}=\"{}\"", escape(value)));
    }
    out.push('>');
    for child in node.children() {
        drawing(child, out);
    }
    out.push_str(&format!("</{name}>"));
}
fn svg(source: &str) -> Html {
    let mut safe = String::new();
    if source.trim_start().starts_with("<svg")
        && let Ok(doc) = roxmltree::Document::parse(source)
        && doc.root_element().has_tag_name("svg")
        && doc
            .descendants()
            .all(|n| n.ancestors().take(65).count() < 65)
    {
        drawing(doc.root_element(), &mut safe);
    }
    Html::from_safe_string(safe)
}

/// Offline fonts and KaTeX for video scene templates (`assets.*` in kit `scene.html`).
pub fn scene_assets() -> Value {
    json!({
        "fonts_css": include_str!(concat!(env!("OUT_DIR"), "/fonts.css")),
        "katex_css": include_str!(concat!(env!("OUT_DIR"), "/katex.css")),
        "katex_js": include_str!("../assets/katex/katex.min.js"),
        "gsap_js": include_str!("../assets/gsap/gsap.min.js"),
    })
}

pub fn render_page(project: &Path, page: &Page, meta: &Value) -> io::Result<String> {
    let dir = project.join("engines/pages");
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.add_filter("rich", rich);
    env.add_filter("svg", svg);
    let asset = |name: &str| fs::read_to_string(dir.join(name));
    let template = asset("page.html.j2")?;
    let labels: Value = serde_json::from_str(&asset("labels.json")?)?;
    let accent = meta["accent"].as_str().unwrap_or("#0284C7");
    if accent.len() != 7
        || !accent.starts_with('#')
        || !accent[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::Error::other("Invalid subject accent"));
    }
    // Preserve line breaks in plain multi-line paragraphs without enabling Markdown or HTML.
    let mut page_css = asset("page.css")?;
    // Glossaries can span several sheets. Break between terms and keep
    // headings with their content instead of printing a lone heading or footer.
    page_css.push_str(
        r#"
.paragraph { white-space: pre-line; }
@media print {
  .heading, .card-title { break-after: avoid; }
  .page .terms { break-inside: auto; }
  .term { break-inside: avoid; }
  .page { padding-bottom: 0; }
  .foot { break-before: avoid; padding-block: .2rem; }
}"#,
    );
    let assets = context! {
        fonts_css=>include_str!(concat!(env!("OUT_DIR"),"/fonts.css")),
        katex_css=>include_str!(concat!(env!("OUT_DIR"),"/katex.css")),
        katex_js=>include_str!("../assets/katex/katex.min.js"),
        katex_autorender_js=>include_str!("../assets/katex/auto-render.min.js"),
        page_css=>page_css,page_js=>asset("page.js")?,
        logo=>fs::read_to_string(project.join("common/brand/logo-small.svg")).unwrap_or_default()
    };
    let empty = json!({});
    let media = |filename: &str| {
        if meta["video"] == true {
            json!({"video":filename})
        } else {
            empty.clone()
        }
    };
    let html = env
        .render_str(
            &template,
            context! {
                page=>page,meta=>meta,labels=>labels,assets=>assets,
                videos=>media("video.mp4"),posters=>media("thumb.jpg"),captions=>if meta["captions"] == false { empty.clone() } else { media("captions.vtt") },frames=>empty
            },
        )
        .map_err(io::Error::other)?;
    let notices = concat!(
        include_str!("../assets/katex/LICENSE"),
        "\n",
        include_str!("../assets/fonts/OFL-IBM-Plex.txt"),
        "\n",
        include_str!("../assets/fonts/OFL-Inter.txt")
    );
    Ok(format!("{html}\n<!--\n{}\n-->", notices.replace("--", "—")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rich_bold_and_static_svg_survive() {
        assert_eq!(
            rich("**قوة** $2^3$ <b>&").to_string(),
            "<strong>قوة</strong> $2^3$ &lt;b&gt;&amp;"
        );
        let clean = svg(r##"<svg viewBox="0 0 10 20" onload="bad()"><foreignObject><p>bad</p></foreignObject><script>bad()</script><use href="https://example.com"/><use href="#ok"/><path d="M0 0" fill="url(https://example.com)"/><text>&lt;5</text></svg>"##).to_string();
        assert_eq!(
            clean,
            r##"<svg viewBox="0 0 10 20"><use></use><use href="#ok"></use><path d="M0 0"></path><text>&lt;5</text></svg>"##
        );
        assert_eq!(svg("<img src='x'/>").to_string(), "");
        assert_eq!(svg("<svg><g>").to_string(), "");
    }

    #[test]
    fn template_escapes_text_and_script_values() {
        let project = tempfile::tempdir().unwrap();
        let engine = project.path().join("engines/pages");
        fs::create_dir_all(&engine).unwrap();
        for name in ["page.css", "page.js", "labels.json"] {
            fs::write(engine.join(name), "{}").unwrap();
        }
        fs::write(engine.join("page.html.j2"),r#"<title>{{ page.title }}</title><script>window.PAGE_ID={{ meta.page_id|tojson }};</script>"#).unwrap();
        let attack = "</script><script>alert(1)</script>";
        let page: Page = serde_json::from_value(
            json!({"kind":"lesson","language":"en","title":attack,"blocks":[]}),
        )
        .unwrap();
        let html = render_page(project.path(), &page, &json!({"page_id":attack})).unwrap();
        assert!(!html.contains(attack));
        assert!(render_page(project.path(), &page, &json!({"accent":"#red;"})).is_err());
    }

    #[test]
    fn offline_fonts_are_embedded() {
        for css in [
            include_str!(concat!(env!("OUT_DIR"), "/fonts.css")),
            include_str!(concat!(env!("OUT_DIR"), "/katex.css")),
        ] {
            assert!(css.contains("@font-face"));
            assert!(
                css.split("url(")
                    .skip(1)
                    .all(|s| s.starts_with("data:font/woff2;base64,"))
            );
        }
    }
}
