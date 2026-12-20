#!/usr/bin/env python3
"""Preview a kit template without the pipeline (mirrors media::build in school-server).

    cargo build -p school-server        # once, to generate the offline font CSS
    python3 engines/hyperframes/kits/preview.py engines/hyperframes/kits/math/table data/work/preview/table
    npx hyperframes render data/work/preview/table --output data/work/preview/table.mp4 --fps 30

Builds fake timing from example.json `lines` (id, text, sec). Needs jinja2 (pip install jinja2)."""
import json, sys, pathlib, subprocess, jinja2, re
proj = pathlib.Path(__file__).resolve().parents[3]
out_dir = sorted([*proj.glob("target/debug/build/school-core-*/out/fonts.css"), *proj.glob("target/debug/build/school-core/*/out/fonts.css")], key=lambda p: p.stat().st_mtime)[-1].parent
assets = {"fonts_css": (out_dir/"fonts.css").read_text(), "katex_css": (out_dir/"katex.css").read_text(),
          "katex_js": (proj/"crates/school-core/assets/katex/katex.min.js").read_text(),
          "gsap_js": (proj/"crates/school-core/assets/gsap/gsap.min.js").read_text()}
brand = json.loads((proj/"common/brand/brand.json").read_text())
def build(tdir, dest):
    ex = json.loads((tdir/"example.json").read_text())
    t = 0.0; timing = []
    for l in ex["lines"]:
        timing.append({"id": l["id"], "text": l["text"], "start": t, "end": t + l["sec"], "words": []}); t += l["sec"]
    data = {"slots": ex["slots"], "timing": timing, "brand": brand, "start": 0.0, "duration": t, "language": ex["language"], "spec": None}
    env = jinja2.Environment(autoescape=True, undefined=jinja2.StrictUndefined)
    html = env.from_string((tdir/"scene.html").read_text()).render(**data, assets=assets)
    payload = json.dumps(data, ensure_ascii=False).replace("<", "\\u003c")
    html = html.replace("<head>", f"<head><script>window.SCENE={payload};</script>", 1)
    dest.mkdir(parents=True, exist_ok=True); (dest/"index.html").write_text(html)
    return t
if __name__ == "__main__":
    tdir = pathlib.Path(sys.argv[1]).resolve(); dest = pathlib.Path(sys.argv[2])
    print(build(tdir, dest))
