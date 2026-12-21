use base64::{Engine, engine::general_purpose::STANDARD};
use std::{env, fs, path::PathBuf};

fn font(path: &str) -> String {
    let bytes = fs::read(format!("assets/{path}")).expect("vendored WOFF2");
    format!(
        "url(data:font/woff2;base64,{}) format('woff2')",
        STANDARD.encode(bytes)
    )
}

fn main() {
    println!("cargo::rerun-if-changed=migrations");
    println!("cargo::rerun-if-changed=assets");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut css = String::new();
    for weight in [400, 500, 600, 700] {
        for (subset, range) in [
            (
                "arabic",
                "U+0600-06FF,U+0750-077F,U+0870-08FF,U+200C-200F,U+FB50-FDFF,U+FE70-FEFF",
            ),
            ("latin", "U+0000-00FF,U+2000-200B,U+2010-206F"),
        ] {
            let src = font(&format!(
                "fonts/ibm-plex-sans-arabic-{subset}-{weight}-normal.woff2"
            ));
            css.push_str(&format!("@font-face{{font-family:'IBM Plex Sans Arabic';font-weight:{weight};src:{src};unicode-range:{range}}}\n"));
        }
    }
    let inter = font("fonts/inter-latin-wght-normal.woff2");
    css.push_str(&format!(
        "@font-face{{font-family:Inter;font-weight:100 900;src:{inter}}}\n"
    ));
    // Chalkboard theme (kits/_base `.board`): Ruqaa handwriting for Arabic, Cabin Sketch for numbers and Latin.
    for weight in [400, 700] {
        for (subset, range) in [
            (
                "arabic",
                "U+0600-06FF,U+0750-077F,U+0870-08FF,U+200C-200E,U+FB50-FDFF,U+FE70-FEFC",
            ),
            ("latin", "U+0000-00FF,U+2000-206F"),
        ] {
            let src = font(&format!("fonts/aref-ruqaa-{subset}-{weight}.woff2"));
            css.push_str(&format!("@font-face{{font-family:'Aref Ruqaa';font-weight:{weight};src:{src};unicode-range:{range};size-adjust:120%}}\n"));
        }
    }
    let sketch = font("fonts/cabin-sketch-latin-700.woff2");
    css.push_str(&format!(
        "@font-face{{font-family:'Cabin Sketch';font-weight:100 900;src:{sketch};unicode-range:U+0000-00FF,U+2000-206F}}"
    ));
    fs::write(out.join("fonts.css"), css).unwrap();

    // Keep just the first (WOFF2) source from each vendored KaTeX font rule.
    let source = fs::read_to_string("assets/katex/katex.min.css").unwrap();
    let mut css = String::new();
    for rule in source.split_inclusive('}') {
        if let Some((start, urls)) = rule.split_once("src:url(fonts/") {
            let (stem, _) = urls.split_once(".woff2)").expect("KaTeX font format");
            let src = font(&format!("katex/fonts/{stem}.woff2"));
            css.push_str(&format!("{start}src:{src}}}"));
        } else {
            css.push_str(rule);
        }
    }
    assert!(!css.contains("url(fonts/"));
    // Let KaTeX break long inline equations between its indivisible bases.
    // Otherwise a single worked solution can widen the entire phone viewport.
    css.push_str(
        ".page .katex{max-width:100%;white-space:normal}.page .katex .base{white-space:nowrap}",
    );
    fs::write(out.join("katex.css"), css).unwrap();
}
