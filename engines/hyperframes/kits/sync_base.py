#!/usr/bin/env python3
"""Copy _base/base.css and _base/base.js into every kit scene.html between the BASE markers.
Scenes stay self-contained (the runner renders one file), and the shared look lives in one place."""
import pathlib, re, sys
kits = pathlib.Path(__file__).resolve().parent
css = (kits / "_base/base.css").read_text(encoding="utf-8").strip()
js = (kits / "_base/base.js").read_text(encoding="utf-8").strip()
changed = 0
for scene in sorted(kits.glob("*/*/scene.html")):
    src = scene.read_text(encoding="utf-8")
    out = re.sub(r"/\* BASE-CSS:START \*/.*?/\* BASE-CSS:END \*/", lambda _: f"/* BASE-CSS:START */\n{css}\n/* BASE-CSS:END */", src, flags=re.S)
    out = re.sub(r"/\* BASE-JS:START \*/.*?/\* BASE-JS:END \*/", lambda _: f"/* BASE-JS:START */\n{js}\n/* BASE-JS:END */", out, flags=re.S)
    if out != src:
        scene.write_text(out, encoding="utf-8"); changed += 1
print(f"synced {changed} scene(s)")
sys.exit(0)
