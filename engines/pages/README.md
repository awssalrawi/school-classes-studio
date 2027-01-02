# engines/pages: HTML page templates (Claude owns the look; Codex owns the renderer)

One template renders all three page kinds (`lesson`, `practice`, `chapter_review`) from a `*.page.json` file (`pipeline/schemas/page.schema.json`) into **one self-contained HTML file**.

## Files
| File | What |
|---|---|
| `page.html.j2` | the template (minijinja; Jinja2-compatible) |
| `page.css` | house style: blue, cards, RTL/LTR via logical properties, print and mobile rules |
| `page.js` | maths rendering call, MCQ instant check, score, progress in `localStorage`, print helper |
| `labels.json` | UI words in `ar` and `en` |
| `samples/*.sample.page.json` | real samples from the Intermediate 1 maths book (lesson [1-1-2] Powers, and a practice page) |

## Render contract (what `render-page` passes to the template)
| Variable | Value |
|---|---|
| `page` | the parsed `*.page.json` |
| `meta` | `{subject, grade, branch, chapter, part, pages, book_title, accent, page_id}`; strings in the class language; `pages` like `"9–10"`; `accent` the subject colour; `page_id` a stable id for saved progress (e.g. `item-123-v2`) |
| `labels` | `labels.json` |
| `assets.fonts_css` | `@font-face` rules for IBM Plex Sans Arabic (arabic + latin subsets, 400/500/600/700) and Inter, **fonts inlined as base64 woff2** |
| `assets.katex_css` | KaTeX CSS with its **woff2** fonts inlined as base64; drop the woff/ttf fallbacks (keeps a page near 0.9 MB) |
| `assets.katex_js`, `assets.katex_autorender_js` | `katex.min.js` and `contrib/auto-render.min.js`, inlined |
| `assets.page_css`, `assets.page_js` | the files here, inlined |
| `assets.logo` | `common/brand/logo-small.svg`, inlined in the header (empty when the file is missing) |
| `videos`, `posters`, `captions` | maps from a `videoEmbed.key` to a URL (relative to the HTML file, or `/media/...` in the app). Empty map → "video is being prepared" box |
| `frames` | map from a `figure` block id (with `source.type = "frame"`) to a data-URI JPEG of that video frame |

Vendor KaTeX (MIT) and the fonts (OFL) into the renderer crate at build time; no network at render time.

## Filters the renderer must register
- `rich`: HTML-escape the string, then turn `**text**` into `<strong>text</strong>`. Leave `$…$` and `$$…$$` as they are: KaTeX renders them in the browser. Nothing else is allowed in text.
- `svg`: pass through only a string that starts with `<svg`, after removing `<script>`, `<foreignObject>`, `on*=` attributes and `href`s that are not `#…`. Anything else renders nothing.
- Built-ins used: `safe`, `tojson`, `min`, `default`.

## Rules the content must follow (the writers' prompts repeat these)
- Maths in `$…$` (inline) or `rule.formula` (display LaTeX, no `$`). Never write exponents as plain digits: `$10^6$`, not `106`.
- SVG figures: `viewBox` set, no fixed width/height, colours from the house palette, Arabic `<text>` with `text-anchor="middle"` and `direction="rtl"`, at least 20 px text.
- **Exercise numbers:** `[[7]]` in a text draws the book's own exercise number in a blue box (`page.js`). One `[[n]]` at the start of a `prompt` replaces the page's question number. Several in a `prompt` or `answer` become a grid, one part per number, each running up to the next `[[n]]`, with no separator between them. Start a part's first `solution` step with its `[[n]]`. On a page that uses them, the page's own 1, 2, 3 count is hidden so numbers never clash. Never write (أ) (ب) or (a) (b) for parts.
- `question.answer` for `mcq` must equal one of `choices` exactly.

## Preview
A preview is just a render with the samples; Codex adds `school render-page <page.json> <out.html>` in 6a. The screenshots in PR descriptions come from that command.
