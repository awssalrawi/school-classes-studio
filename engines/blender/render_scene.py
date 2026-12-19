"""Headless entry point. Only trusted repository kits supply Blender code."""
import json
import runpy
import sys
from pathlib import Path

import bpy


def render():
    spec_path = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
    spec = json.loads(spec_path.read_text(encoding="utf-8"))
    model = spec["model"]
    if not model or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-" for c in model):
        raise ValueError("Invalid Blender kit name")
    kit = Path(__file__).resolve().parent / "kit" / (model + ".py")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    runpy.run_path(str(kit))["build"](scene, spec)
    if not scene.camera:
        raise ValueError("Kit did not set a camera")
    scene.frame_start = 1
    scene.frame_end = spec["frames"]
    scene.frame_step = 1
    scene.render.fps = 30
    scene.render.fps_base = 1
    scene.render.resolution_x = 1920
    scene.render.resolution_y = 1080
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.filepath = str(spec_path.parent / "frames" / "frame-####")
    bpy.ops.render.render(animation=True)


render()
