"""The النور logo opening: brick letters push out of a blue wall, then the sun (the dot of the noon) lights up.

blender -b --factory-startup -P engines/blender/logo_intro.py -- <logo.svg> <brand.json> <output folder> <frames> [only this frame]
Writes frame-0001.png and on, 1080p at 30 fps. The runner renders it once and keeps it until a source file changes.
"""
import json
import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Vector

args = sys.argv[sys.argv.index("--") + 1:]
svg = Path(args[0]).read_text(encoding="utf-8")
colours = json.loads(Path(args[1]).read_text(encoding="utf-8"))["colors"]
out, count = Path(args[2]).resolve(), int(args[3])
UNIT, MIDDLE = 1 / 300, 767  # SVG units to metres, and the SVG x that sits in the middle of the frame
WALL = 0.47  # y of the wall; the letters stand out from it towards the camera (-y)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def link(name, data):
    ob = bpy.data.objects.new(name, data)
    scene.collection.objects.link(ob)
    return ob


def colour(h):
    return tuple(((int(h[i:i + 2], 16) / 255 + 0.055) / 1.055) ** 2.4 for i in (1, 3, 5)) + (1,)


def point(x, y):
    return Vector(((x - MIDDLE) * UNIT, -y * UNIT, 0))


def material(name, rgba, rough, glow=0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = rgba
    b.inputs["Roughness"].default_value = rough
    if glow:
        b.inputs["Emission Color"].default_value = rgba
        b.inputs["Emission Strength"].default_value = glow
    return m


def outlines(path):
    """The absolute SVG commands M L H V Q C Z as closed lists of cubic segments."""
    tokens = iter(re.findall(r"[A-Za-z]|-?\d+(?:\.\d+)?", path))
    loops, loop, cmd, x, y, pos, start = [], [], None, 0, 0, None, None

    def line(to):
        if (to - pos).length > 1e-6:
            loop.append((pos, pos.lerp(to, 1 / 3), pos.lerp(to, 2 / 3), to))

    for t in tokens:
        if t.isalpha():
            cmd = t
            if cmd == "Z":
                line(start)
                loops.append(loop)
                loop = []
                continue
            t = next(tokens)
        num = lambda: float(next(tokens))
        if cmd == "M":
            x, y = float(t), num()
            pos = start = point(x, y)
            cmd = "L"
            continue
        if cmd in "LHV":
            if cmd == "L":
                x, y = float(t), num()
            elif cmd == "H":
                x = float(t)
            else:
                y = float(t)
            to = point(x, y)
            line(to)
        elif cmd == "Q":
            c = point(float(t), num())
            x, y = num(), num()
            to = point(x, y)
            loop.append((pos, pos.lerp(c, 2 / 3), to.lerp(c, 2 / 3), to))
        elif cmd == "C":
            c1, c2 = point(float(t), num()), point(num(), num())
            x, y = num(), num()
            to = point(x, y)
            loop.append((pos, c1, c2, to))
        else:
            raise ValueError(f"Unsupported path command {cmd}")
        pos = to
    return loops


def bricks():
    m = material("brick", (1, 1, 1, 1), 0.85)
    nodes, wire = m.node_tree.nodes, m.node_tree.links.new
    add = lambda kind: nodes.new("ShaderNode" + kind)
    geo, pos, normal = add("NewGeometry"), add("SeparateXYZ"), add("SeparateXYZ")
    wire(geo.outputs["Position"], pos.inputs[0])
    wire(geo.outputs["True Normal"], normal.inputs[0])
    # On faces that look sideways the bricks run along the depth, not along the width.
    size, side, along, uv = add("Math"), add("Math"), add("Mix"), add("CombineXYZ")
    size.operation, side.operation, side.inputs[1].default_value, along.data_type = "ABSOLUTE", "GREATER_THAN", 0.6, "FLOAT"
    wire(normal.outputs["X"], size.inputs[0])
    wire(size.outputs[0], side.inputs[0])
    wire(side.outputs[0], along.inputs[0])
    wire(pos.outputs["X"], along.inputs[2])
    wire(pos.outputs["Y"], along.inputs[3])
    wire(along.outputs[0], uv.inputs[0])
    wire(pos.outputs["Z"], uv.inputs[1])
    brick = add("TexBrick")
    wire(uv.outputs[0], brick.inputs["Vector"])
    for key, value in {"Scale": 1, "Brick Width": 0.36, "Row Height": 0.15, "Mortar Size": 0.011, "Mortar Smooth": 0.3,
                       "Color1": colour("#F2E3C6"), "Color2": colour("#D9B98A"), "Mortar": colour("#9C7B55")}.items():
        brick.inputs[key].default_value = value
    noise, groove, rough = add("TexNoise"), add("Bump"), add("Bump")
    noise.inputs["Scale"].default_value = 14
    wire(geo.outputs["Position"], noise.inputs["Vector"])
    groove.invert = True
    groove.inputs["Strength"].default_value, rough.inputs["Strength"].default_value = 0.9, 0.25
    groove.inputs["Distance"].default_value = rough.inputs["Distance"].default_value = 0.02
    wire(brick.outputs["Fac"], groove.inputs["Height"])
    wire(noise.outputs[0], rough.inputs["Height"])
    wire(groove.outputs[0], rough.inputs["Normal"])
    b = nodes["Principled BSDF"]
    wire(brick.outputs["Color"], b.inputs["Base Color"])
    wire(rough.outputs[0], b.inputs["Normal"])
    return m


# Letters: one object for each joined group of letters, from right to left.
curve = bpy.data.curves.new("word", "CURVE")
curve.dimensions, curve.fill_mode = "2D", "BOTH"
curve.extrude, curve.bevel_depth, curve.bevel_resolution = 0.42, 0.035, 4
for loop in outlines(re.search(r'<g id="word"[^>]*><path d="([^"]+)"', svg).group(1)):
    sp = curve.splines.new("BEZIER")
    sp.bezier_points.add(len(loop) - 1)
    sp.use_cyclic_u, sp.resolution_u = True, 16
    for i, (p0, c1, _, _) in enumerate(loop):
        b = sp.bezier_points[i]
        b.handle_left_type = b.handle_right_type = "FREE"
        b.co, b.handle_right, b.handle_left = p0, c1, loop[i - 1][2]
word = link("word", curve)
word.rotation_euler.x = math.pi / 2
bpy.context.view_layer.objects.active = word
word.select_set(True)
bpy.ops.object.convert(target="MESH")
word = bpy.context.object
word.data.materials.clear()
word.data.materials.append(bricks())
bpy.context.view_layer.update()
lift = -min((word.matrix_world @ v.co).z for v in word.data.vertices)
word.location.z = lift
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.remove_doubles(threshold=0.0005)  # the fronts and sides start as separate pieces
bpy.ops.mesh.separate(type="LOOSE")
bpy.ops.object.mode_set(mode="OBJECT")
letters = sorted(bpy.context.selected_objects, key=lambda o: -max(v.co.x for v in o.data.vertices))

# Wall
mesh = bpy.data.meshes.new("wall")
mesh.from_pydata([(-24, WALL, -14), (24, WALL, -14), (24, WALL, 18), (-24, WALL, 18)], [], [(0, 1, 2, 3)])
mesh.materials.append(material("wall", colour(colours["primaryDark"]), 0.6))
link("wall", mesh)

# Sun
cx, cy, r = map(float, re.search(r'class="core" cx="(-?\d+)" cy="(-?\d+)" r="(\d+)"', svg).groups())
centre, r = point(cx, cy), r * UNIT * 1.12
sun = link("sun", None)
sun.location = (centre.x, 0.12, centre.y + lift + 0.05)
shine = material("sun", colour("#FFAE0A"), 0.4, 0.75)


def ball(location, scale, angle=0):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=1, segments=64, ring_count=32)
    ob = bpy.context.object
    bpy.ops.object.shade_smooth()
    ob.location, ob.scale, ob.rotation_euler, ob.parent = location, scale, (0, -angle, 0), sun
    ob.data.materials.append(shine)


ball((0, 0, 0), (r, r, r))
for i in range(8):
    a, n = math.pi * i / 4, r * (0.62 if i % 2 == 0 else 0.42)
    d = r * 1.42 + n / 2
    ball((d * math.cos(a), 0, d * math.sin(a)), (n / 2 + r * 0.1, r * 0.15, r * 0.15), a)


def aim(ob, at, to):
    ob.location = at
    ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


def light(kind, at, energy, rgb, size):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = energy, rgb
    if kind == "AREA":
        data.size = size
    else:
        data.shadow_soft_size, data.use_shadow = size, False
    aim(link(kind, data), at, (0, 0, 1.6))
    return data


light("AREA", (-6, -7, 8), 1000, (1, 0.97, 0.92), 5)
light("AREA", (8, -7, 3), 260, (0.8, 0.92, 1), 6)
glow = [(light("POINT", (centre.x + 0.03, 0.2, sun.location.z), 0, (1, 0.84, 0.5), 0.3), 20),
        (light("POINT", (centre.x, -0.6, sun.location.z + 0.05), 0, (1, 0.75, 0.3), 0.2), 24)]
scene.world = bpy.data.worlds.new("world")
scene.world.use_nodes = True
sky = scene.world.node_tree.nodes["Background"]
sky.inputs[0].default_value, sky.inputs[1].default_value = colour("#BFE3F7"), 0.45
camera = link("camera", bpy.data.cameras.new("camera"))
camera.data.lens = 50
scene.camera = camera

scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising = 40, True
try:  # the Mac's graphics chip is much faster; without it Blender uses the processor
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "METAL"
    scene.cycles.device, scene.cycles.denoising_use_gpu = "GPU", True
except (TypeError, KeyError, AttributeError):
    pass
scene.view_settings.view_transform = "Standard"
scene.render.resolution_x, scene.render.resolution_y, scene.render.resolution_percentage = 1920, 1080, 100
scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGB"

ease = lambda t: 1 - (1 - min(max(t, 0), 1)) ** 3
rest = [o.location.y for o in letters]
strength = shine.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"]
out.mkdir(parents=True, exist_ok=True)
for f in [int(args[4]) - 1] if len(args) > 4 else range(count):
    t = f / 30
    for i, ob in enumerate(letters):
        ob.location.y = rest[i] + 0.96 * (1 - ease((t - 0.05 - 0.2 * i) / 0.6))
    k = min(max((t - 0.95) / 0.45, 0), 1)
    on = ease(k)
    sun.scale = (max(1 + 2 * (k - 1) ** 3 + (k - 1) ** 2, 0.001),) * 3
    sun.rotation_euler.y = -1.2 * (1 - ease((t - 0.95) / 0.9))
    strength.default_value = 0.75 * on
    for data, energy in glow:
        data.energy = energy * on
    aim(camera, (-3.9 + 0.7 * f / count, -10 + 0.35 * f / count, 0.9 + 0.1 * f / count), (0.05, 0, 1.75))
    scene.render.filepath = str(out / f"frame-{f + 1:04}.png")
    bpy.ops.render.render(write_still=True)
