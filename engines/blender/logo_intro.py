"""The النور logo opening: a spark wakes an AI network, its light writes the word from right to left in
thousands of small blocks, then lands as the dot of the noon and the sunrise turns the blocks into the finished logo.

blender -b --factory-startup -P engines/blender/logo_intro.py -- <logo.svg> <brand.json> <output folder> <frames> [only these frames, 12,40]
Writes frame-0001.png and on (1080p, 30 fps) and sound.wav. The runner renders it once and keeps it until a source file changes.
"""
import json
import math
import re
import sys
import wave
from pathlib import Path

import bpy
import numpy as np
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

args = sys.argv[sys.argv.index("--") + 1:]
svg = Path(args[0]).read_text(encoding="utf-8")
colours = json.loads(Path(args[1]).read_text(encoding="utf-8"))["colors"]
out, count = Path(args[2]).resolve(), int(args[3])
only = [int(n) for n in args[4].split(",")] if len(args) > 4 else None
draft = len(args) > 5  # half size and few samples
FPS = 30
UNIT, MIDDLE = 1 / 300, 767  # SVG units to metres, and the SVG x that sits in the middle of the frame
DEPTH, CELL = 0.40, 0.08  # thickness of the letters, size of a block
WRITE, LAND, RISEN = (0.75, 1.85), 2.35, 3.0  # the light writes, lands on the noon, and has reached every letter
rng = np.random.default_rng(7)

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


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def out_cubic(t):
    return 1 - (1 - np.clip(t, 0, 1)) ** 3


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



class Nodes:
    """A short way to write shader graphs."""

    def __init__(self, tree):
        self.tree = tree
        tree.nodes.clear()

    def add(self, kind, **values):
        n = self.tree.nodes.new("ShaderNode" + kind)
        for key, v in values.items():
            setattr(n, key, v)
        return n

    def put(self, socket, v):
        if isinstance(v, bpy.types.NodeSocket):
            self.tree.links.new(v, socket)
        else:
            socket.default_value = v

    def math(self, op, a, b=0.0, clamp=False):
        n = self.add("Math", operation=op, use_clamp=clamp)
        self.put(n.inputs[0], a)
        self.put(n.inputs[1], b)
        return n.outputs[0]

    def value(self, name):
        n = self.add("Value")
        controls.setdefault(name, []).append(n.outputs[0])
        return n.outputs[0]

    def mix(self, fac, a, b):
        n = self.add("Mix", data_type="RGBA")
        self.put(n.inputs[0], fac)
        self.put(n.inputs[6], a)
        self.put(n.inputs[7], b)
        return n.outputs[2]

    def shaders(self, fac, a, b):
        n = self.add("MixShader")
        self.put(n.inputs[0], fac)
        self.put(n.inputs[1], a)
        self.put(n.inputs[2], b)
        return n.outputs[0]

    def glow(self, rgb, strength):
        n = self.add("Emission")
        self.put(n.inputs[0], rgb)
        self.put(n.inputs[1], strength)
        return n.outputs[0]

    def from_sun(self):
        """Distance from the dot of the noon, seen from the front."""
        geo, d = self.add("NewGeometry"), self.add("VectorMath", operation="DISTANCE")
        flat = self.add("VectorMath", operation="MULTIPLY")
        flat.inputs[1].default_value = (1, 0, 1)
        self.put(flat.inputs[0], geo.outputs["Position"])
        self.put(d.inputs[0], flat.outputs[0])
        d.inputs[1].default_value = (SUN.x, 0, SUN.z)
        return d.outputs["Value"]

    def finish(self, shader):
        o = self.add("OutputMaterial" if self.tree.type == "SHADER" else "")
        self.put(o.inputs[0], shader)


controls = {}  # animated numbers in the materials


def material(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    return m, Nodes(m.node_tree)


def set_control(name, v):
    for socket in controls.get(name, []):
        socket.default_value = float(v)


# The word, as one solid piece with rounded edges.
curve = bpy.data.curves.new("word", "CURVE")
curve.dimensions, curve.fill_mode = "2D", "BOTH"
curve.extrude, curve.bevel_depth, curve.bevel_resolution = DEPTH / 2 - 0.032, 0.032, 5
for loop in outlines(re.search(r'<g id="word"[^>]*><path d="([^"]+)"', svg).group(1)):
    sp = curve.splines.new("BEZIER")
    sp.bezier_points.add(len(loop) - 1)
    sp.use_cyclic_u, sp.resolution_u = True, 20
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
bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
lift = -min(v.co.z for v in word.data.vertices)
word.data.transform(Matrix.Translation((0, 0, lift)))
word.data.update()
cx, cy, r = map(float, re.search(r'class="core" cx="(-?\d+)" cy="(-?\d+)" r="(\d+)"', svg).groups())
c = point(cx, cy)
SUN, R = Vector((c.x, -0.05, c.y + lift + 0.05)), r * UNIT * 1.12

# Blocks: a grid cut to the shape of the letters.
verts = np.array([v.co[:] for v in word.data.vertices])
lo, hi = verts.min(0), verts.max(0)
tree = BVHTree.FromObject(word, bpy.context.evaluated_depsgraph_get())
layers = round(DEPTH / CELL)
home = []
for x in np.arange(lo[0] + CELL / 2, hi[0], CELL):
    for z in np.arange(lo[2] + CELL / 2, hi[2], CELL):
        hit = tree.ray_cast(Vector((x, -5, z)), Vector((0, 1, 0)))
        if hit[0] is not None and hit[0].y < 0:
            home += [(x, -DEPTH / 2 + CELL * (k + 0.5), z) for k in range(layers)]
home = np.array(home)
n = len(home)

# The network behind the word. Blocks wait on its nodes.
NODES = 420
net = np.column_stack([rng.uniform(-9, 9, NODES), rng.uniform(0.9, 8, NODES), rng.uniform(-3.2, 7.4, NODES)])
START = np.array([2.6, -1.2, 2.2])  # where the spark appears
gap = np.linalg.norm(net[:, None] - net[None], axis=2)
edges = sorted({tuple(sorted((i, int(j)))) for i in range(NODES) for j in np.argsort(gap[i])[1:5]})


def tubes(name, pairs, radius):
    v, f, reach = [], [], []
    for a, b in pairs:
        d = (b - a) / np.linalg.norm(b - a)
        u = np.cross(d, (0.3, 0.2, 0.93))
        u /= np.linalg.norm(u)
        w, k = np.cross(d, u), len(v)
        for end in (a, b):
            v += [end + radius * (u * math.cos(q) + w * math.sin(q)) for q in (0, 2.094, 4.189)]
        f += [(k + i, k + (i + 1) % 3, k + 3 + (i + 1) % 3, k + 3 + i) for i in range(3)]
    for p in net:  # a small jewel on every node
        k = len(v)
        v += [p + 0.045 * np.array(q) for q in ((1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))]
        f += [(k + i, k + (i + 1) % 4, k + 4) for i in range(4)] + [(k + (i + 1) % 4, k + i, k + 5) for i in range(4)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for p in v], [], f)
    return link(name, mesh)


web = tubes("web", [(net[a], net[b]) for a, b in edges], 0.0075)
m, g = material("web")
geo, d = g.add("NewGeometry"), g.add("VectorMath", operation="DISTANCE")
g.put(d.inputs[0], geo.outputs["Position"])
d.inputs[1].default_value = START
away = g.math("SUBTRACT", g.value("wake"), d.outputs["Value"])  # > 0 once the wave has passed
lit = g.math("MULTIPLY", away, 4.0, True)
pulse = g.math("POWER", 2.718, g.math("MULTIPLY", g.math("MAXIMUM", away, 0.0), -1.3))
power = g.math("MULTIPLY", lit, g.math("ADD", g.math("MULTIPLY", pulse, 7.0), g.value("web")))
see = g.add("BsdfTransparent")
ray = g.add("LightPath")
g.finish(g.shaders(g.math("MULTIPLY", lit, 1.0), see.outputs[0], g.glow(colour("#38BDF8"), power)))
web.data.materials.append(m)

cube = np.array([(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]) * CELL * 0.47
quads = np.array([(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])


def swarm(name, amount):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(np.zeros((amount * 8, 3)).tolist(), [], (quads[None] + np.arange(amount)[:, None, None] * 8).reshape(-1, 4).tolist())
    mesh.attributes.new("velocity", "FLOAT_VECTOR", "POINT")
    mesh.attributes.new("heat", "FLOAT", "POINT")
    return link(name, mesh)


def show(ob, now, step, heat):
    """Put the eight corners of every block in place. The velocity gives motion blur."""
    mesh = ob.data
    mesh.vertices.foreach_set("co", now.reshape(-1))
    mesh.attributes["velocity"].data.foreach_set("vector", ((now - step) * FPS).reshape(-1))
    mesh.attributes["heat"].data.foreach_set("value", np.repeat(heat, 8))
    mesh.update()


blocks = swarm("blocks", n)
m, g = material("blocks")
heat = g.add("Attribute", attribute_name="heat").outputs["Fac"]
body = g.add("BsdfPrincipled")
body.inputs["Base Color"].default_value = colour("#0EA5E9")
body.inputs["Roughness"].default_value, body.inputs["Metallic"].default_value = 0.22, 0.35
hot = g.glow(g.mix(g.math("MULTIPLY", g.math("SUBTRACT", heat, 0.7), 1.2, True), colour("#0284C7"), colour("#7DD3FC")), g.math("MULTIPLY", heat, 1.05))
add = g.add("AddShader")
g.put(add.inputs[0], body.outputs[0])
g.put(add.inputs[1], hot)
gone = g.math("LESS_THAN", g.from_sun(), g.value("front"))
g.finish(g.shaders(gone, add.outputs[0], g.add("BsdfTransparent").outputs[0]))
blocks.data.materials.append(m)

m, g = material("word")
body = g.add("BsdfPrincipled")
geo, sep = g.add("NewGeometry"), g.add("SeparateXYZ")
g.put(sep.inputs[0], geo.outputs["Normal"])
side = g.math("MULTIPLY", g.math("SUBTRACT", g.math("ADD", sep.outputs["Y"], 1.0), 0.12), 3.0, True)  # 0 on the front, 1 on the sides
g.put(body.inputs["Base Color"], g.mix(side, colour("#F4FAFF"), colour("#FFB020")))
body.inputs["Emission Color"].default_value = colour("#FF9F0A")
g.put(body.inputs["Emission Strength"], g.math("MULTIPLY", side, 0.35))
body.inputs["Roughness"].default_value, body.inputs["Coat Weight"].default_value, body.inputs["Coat Roughness"].default_value = 0.28, 0.6, 0.06
behind = g.math("SUBTRACT", g.value("front"), g.from_sun())
edge = g.math("POWER", 2.718, g.math("MULTIPLY", g.math("MAXIMUM", behind, 0.0), -5.0))
add = g.add("AddShader")
g.put(add.inputs[0], body.outputs[0])
g.put(add.inputs[1], g.glow(colour("#FFC247"), g.math("MULTIPLY", edge, g.value("edge"))))
g.finish(g.shaders(g.math("GREATER_THAN", behind, 0.0), g.add("BsdfTransparent").outputs[0], add.outputs[0]))
word.data.materials.clear()
word.data.materials.append(m)

# Sun
sun = link("sun", None)
sun.location = SUN
shine, g = material("sun")
facing = g.add("LayerWeight")
facing.inputs[0].default_value = 0.35
g.finish(g.glow(g.mix(facing.outputs["Facing"], colour("#FFE27A"), colour("#FF9F0A")), g.value("sun")))
spikes = []


def ball(location, scale, angle=0):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=1, segments=48, ring_count=24)
    ob = bpy.context.object
    bpy.ops.object.shade_smooth()
    ob.location, ob.scale, ob.rotation_euler, ob.parent = location, scale, (0, -angle, 0), sun
    ob.data.materials.append(shine)
    return ob


core = ball((0, 0, 0), (R, R, R))
for i in range(8):
    a, size = math.pi * i / 4, R * (0.62 if i % 2 == 0 else 0.42)
    d = R * 1.42 + size / 2
    spikes.append((ball((0, 0, 0), (1, 1, 1), a), a, d, (size / 2 + R * 0.1, R * 0.13, R * 0.13)))

# Spark and its tail
spark = ball((0, 0, 0), (1, 1, 1))
spark.parent = None
spark.data.materials.clear()
m, g = material("spark")
g.finish(g.glow(colour("#FFF3C4"), 30.0))
spark.data.materials.append(m)
TAIL = 420
tail = swarm("tail", TAIL)
m, g = material("tail")
heat = g.add("Attribute", attribute_name="heat").outputs["Fac"]
g.finish(g.glow(g.mix(heat, colour("#F59E0B"), colour("#FFF0B8")), g.math("MULTIPLY", heat, 9.0)))
tail.data.materials.append(m)
t_born = np.sort(rng.uniform(0.25, LAND, TAIL))
t_dir, t_life = rng.normal(0, 1, (TAIL, 3)), rng.uniform(0.35, 0.9, TAIL)

# Sky behind everything, from night to morning
mesh = bpy.data.meshes.new("sky")
mesh.from_pydata([(-40, 12, -25), (40, 12, -25), (40, 12, 30), (-40, 12, 30)], [], [(0, 1, 2, 3)])
m, g = material("sky")
far = g.math("MULTIPLY", g.from_sun(), 1 / 10.5, True)
night = g.mix(far, colour("#0A2C55"), colour("#020A18"))
day = g.mix(g.math("POWER", far, 0.75), colour("#2BA6E6"), colour("#023E66"))
g.finish(g.glow(g.mix(g.value("dawn"), night, day), 1.0))
mesh.materials.append(m)
link("sky", mesh)

# A dark mirror under the word, fading out with distance
mesh = bpy.data.meshes.new("floor")
mesh.from_pydata([(-30, -14, -0.06), (30, -14, -0.06), (30, 11.9, -0.06), (-30, 11.9, -0.06)], [], [(0, 1, 2, 3)])
m, g = material("floor")
geo, sep = g.add("NewGeometry"), g.add("SeparateXYZ")
g.put(sep.inputs[0], geo.outputs["Position"])
fade = g.math("SUBTRACT", 1.0, g.math("MULTIPLY", g.math("ABSOLUTE", sep.outputs["Y"]), 1 / 4.5, True), True)
mirror = g.add("BsdfGlossy")
mirror.inputs["Roughness"].default_value = 0.16
g.finish(g.shaders(g.math("MULTIPLY", fade, 0.34), g.add("BsdfTransparent").outputs[0], mirror.outputs[0]))
mesh.materials.append(m)
link("floor", mesh)


def aim(ob, at, to):
    ob.location = at
    ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


def light(kind, at, rgb, size):
    data = bpy.data.lights.new(kind, kind)
    data.color = rgb
    if kind == "AREA":
        data.size = size
    else:
        data.shadow_soft_size = size
    ob = link(kind, data)
    aim(ob, at, (0, 0, 1.6))
    return ob


key, fill = light("AREA", (-6, -8, 8), (1, 0.97, 0.92), 5), light("AREA", (8, -7, 2.5), (0.6, 0.85, 1), 6)
rim = light("AREA", (0, 5, 8), (0.35, 0.75, 1), 8)
lamp = light("POINT", START, (1, 0.85, 0.5), 0.12)
scene.world = bpy.data.worlds.new("world")
scene.world.use_nodes = True
air = scene.world.node_tree.nodes["Background"]
camera = link("camera", bpy.data.cameras.new("camera"))
camera.data.dof.use_dof, camera.data.dof.aperture_fstop = True, 0.35
scene.camera = camera

scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising = 24 if draft else 96, True
scene.cycles.max_bounces, scene.cycles.transparent_max_bounces = 6, 24
scene.cycles.sample_clamp_indirect = 4
scene.render.use_motion_blur, scene.render.motion_blur_shutter = True, 0.5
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
scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
scene.render.resolution_percentage = 50 if draft else 100
scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGB"

# Bloom around everything that gives light
comp = bpy.data.node_groups.new("finish", "CompositorNodeTree")
scene.compositing_node_group = comp
comp.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
layer, glare, final = comp.nodes.new("CompositorNodeRLayers"), comp.nodes.new("CompositorNodeGlare"), comp.nodes.new("NodeGroupOutput")
for key_, v in {"Type": "Bloom", "Quality": "High", "Threshold": 1.0, "Strength": 0.55, "Size": 0.6, "Smoothness": 0.3}.items():
    glare.inputs[key_].default_value = v
comp.links.new(layer.outputs["Image"], glare.inputs["Image"])
beams = comp.nodes.new("CompositorNodeGlare")  # shafts of light from the sun as it rises
for key_, v in {"Type": "Sun Beams", "Quality": "High", "Threshold": 1.6, "Size": 0.45}.items():
    beams.inputs[key_].default_value = v
comp.links.new(glare.outputs["Image"], beams.inputs["Image"])
comp.links.new(beams.outputs["Image"], final.inputs[0])

# How everything moves
right, left = hi[0], lo[0]
pass_time = WRITE[0] + (right - home[:, 0]) / (right - left) * (WRITE[1] - WRITE[0])
arrive = pass_time + rng.uniform(0, 0.3, n)
travel = rng.uniform(0.55, 0.95, n)
spot = net[rng.integers(0, NODES, n)] + rng.normal(0, 0.16, (n, 3))
wake_at = 0.1 + np.linalg.norm(spot - START, axis=1) / 14
bend = (spot + home) / 2 + np.column_stack([rng.normal(1.2, 1.3, n), rng.uniform(-5.5, -1.5, n), rng.normal(0.6, 1.3, n)])
spin = rng.normal(0, 5, (n, 3))
flicker = rng.uniform(0.45, 1.35, n)  # every block has its own brightness


def turned(angles, size, centre):
    """Corners of every block after turning it by its three angles."""
    (sx, sy, sz), (kx, ky, kz) = np.sin(angles).T, np.cos(angles).T
    rot = np.stack([ky * kz, sx * sy * kz - kx * sz, kx * sy * kz + sx * sz,
                    ky * sz, sx * sy * sz + kx * kz, kx * sy * sz - sx * kz,
                    -sy, sx * ky, kx * ky], 1).reshape(-1, 3, 3)
    return np.einsum("nij,vj->nvi", rot, cube) * np.asarray(size)[:, None, None] + centre[:, None]


def block_state(t):
    k = np.clip((t - (arrive - travel)) / travel, 0, 1)
    e = (k ** 1.6 * (3 - 2 * k ** 1.0) / 1.0).clip(0, 1)[:, None]
    at = (1 - e) ** 2 * spot + 2 * e * (1 - e) * bend + e ** 2 * home
    born = smooth((t - wake_at) / 0.25)
    size = born * (0.34 + 0.66 * e[:, 0] ** 2)
    since = t - arrive
    warmth = np.where(since < 0, 0.75 + 0.5 * k, (1.6 * np.exp(-np.maximum(since, 0) * 6) + 0.12) * flicker)
    return turned(spin * (1 - e), size, at), warmth


def spark_at(t):
    a, b = WRITE
    wp = [(0, START), (0.45, START + (0.5, -0.5, 0.35)), (a, np.array([right + 0.15, -0.75, 2.1])),
          (b, np.array([left - 0.1, -0.75, 1.1])), (b + 0.22, np.array([left + 1.3, -1.3, 3.5])), (LAND, np.array(SUN))]
    for (t0, p0), (t1, p1) in zip(wp, wp[1:]):
        if t <= t1:
            k = (t - t0) / (t1 - t0)
            if t0 == a:  # the writing stroke goes up and down like a pen
                p = p0 + (p1 - p0) * k
                p[2] += 0.75 * math.sin(k * math.pi * 5)
                return p
            return p0 + (p1 - p0) * smooth(k)
    return np.array(SUN)


def tail_state(t):
    age = t - t_born
    k = np.clip(age / t_life, 0, 1)
    at = np.array([spark_at(b) for b in t_born]) + t_dir * (0.03 + 0.28 * k[:, None]) - np.outer(k ** 2 * 0.25, (0, 0, 1))
    size = np.where(age > 0, 0.42 * (1 - k) ** 1.5, 0)
    return turned(t_dir * 3 * age[:, None], size, at), np.where(age > 0, 1 - k, 0)


def sound(path):
    """Everything is calculated here, so the music is ours: a rising breath, a glass note for each part written, a sunrise chord."""
    rate = 48000
    total = count / FPS
    t = np.arange(int(rate * total)) / rate
    noise, mix, wet = np.random.default_rng(3).normal(0, 1, len(t)), np.zeros(len(t)), np.zeros(len(t))

    def note(at, hz, level, decay, attack=0.004, parts=((1, 1), (2, 0.35), (3.01, 0.15), (5.4, 0.06))):
        s = np.maximum(t - at, 0)
        env = (t >= at) * np.minimum(s / attack, 1) * level
        return sum(env * a * np.exp(-s * decay * (0.6 + 0.4 * h)) * np.sin(2 * np.pi * hz * h * s) for h, a in parts)

    wet += note(0.05, 1318.5, 0.10, 5)
    swell = np.clip(t / LAND, 0, 1) ** 2 * (t < LAND) * np.clip((LAND - t) / 0.05, 0, 1)
    mix += 0.16 * swell * (np.sin(2 * np.pi * 65.4 * t) + 0.6 * np.sin(2 * np.pi * 98 * t) + 0.3 * np.sin(2 * np.pi * 130.8 * t))
    spectrum_bands = 24  # air that rises in pitch: bands of noise that open one after another
    f, hz = np.fft.rfft(noise), np.fft.rfftfreq(len(t), 1 / rate)
    for i in range(spectrum_bands):
        mid = 250 * 2 ** (i / 4.5)
        band = np.fft.irfft(f * np.exp(-((np.log2(np.maximum(hz, 1) / mid)) ** 2) * 18), len(t))
        when = 0.35 + 1.9 * i / spectrum_bands
        mix += 0.024 * band / (band.std() + 1e-9) * np.exp(-((t - when) / 0.28) ** 2) * (0.35 + 0.65 * i / spectrum_bands) * (t < LAND + 0.05)
    scale = [523.25, 587.33, 659.25, 783.99, 880]
    pick = np.random.default_rng(5)
    for i in range(20):
        at = WRITE[0] + 0.1 + (WRITE[1] - WRITE[0] + 0.1) * i / 19 + pick.uniform(-0.012, 0.012)
        wet += note(at, scale[i % 5] * 2 ** (1 + i // 10), 0.05 + 0.03 * i / 19, 8)
    for hz_, level in ((130.81, 0.20), (196, 0.14), (261.63, 0.15), (392, 0.12), (523.25, 0.13), (659.25, 0.12), (987.77, 0.05), (1046.5, 0.07)):
        wet += note(LAND, hz_, level * 1.5, 0.75, 0.012)
    s = np.maximum(t - LAND, 0)
    mix += (t >= LAND) * 0.42 * np.exp(-s * 6) * np.sin(2 * np.pi * (48 * s + 5 * (1 - np.exp(-s * 18)))) * np.minimum(s / 0.006, 1)
    for i, hz_ in enumerate((1568, 2093, 2637, 3136)):
        wet += note(LAND + 0.14 + 0.1 * i, hz_, 0.045, 2.5)
    tail_t = np.arange(int(rate * 1.6)) / rate  # the room
    room = np.random.default_rng(9).normal(0, 1, len(tail_t)) * np.exp(-tail_t * 4.2)
    size = len(t) + len(room)
    echo = np.fft.irfft(np.fft.rfft(wet, size) * np.fft.rfft(room, size), size)[:len(t)]
    mix += wet + 0.22 * echo / (np.abs(echo).max() + 1e-9) * np.abs(wet).max()
    mix *= np.clip((total - t) / 0.35, 0, 1)
    mix = np.tanh(mix / np.abs(mix).max() * 1.15) * 0.62
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes((mix * 32767).astype("<i2").tobytes())


out.mkdir(parents=True, exist_ok=True)
sound(out / "sound.wav")
for f in [n_ - 1 for n_ in only] if only else range(count):
    t = f / FPS
    now, warmth = block_state(t)
    show(blocks, now, block_state(t - 1 / FPS)[0], warmth)
    now, warmth = tail_state(t)
    show(tail, now, tail_state(t - 1 / FPS)[0], warmth)
    dawn, since = float(smooth((t - LAND) / 0.75)), t - LAND
    set_control("wake", 0.2 + 15 * max(t - 0.08, 0) ** 1.15)
    set_control("web", 0.55 + 0.05 * dawn)
    set_control("front", 0 if since <= 0 else 0.1 + 6.2 * (since / (RISEN - LAND)) ** 1.25)
    set_control("edge", 5.5 * (1 - float(smooth((since - 0.2) / 0.6))))
    set_control("dawn", dawn)
    set_control("sun", 1.9 + 4 * math.exp(-max(since, 0) * 3.5))
    # The spark pulses once as it appears, then travels.
    spark.location = spark_at(t)
    near = 0.05 + 0.1 * math.exp(-((t - 0.22) / 0.13) ** 2)
    spark.scale = (near * float(since < 0.03),) * 3
    lamp.location = Vector(spark_at(t)) + Vector((0, -0.35 * float(since > 0), 0))
    lamp.data.energy = 130 if since < 0 else 70 + 260 * math.exp(-since * 4)
    k = min(max(since / 0.45, 0), 1)
    core.scale = (R * max(1 + 2.4 * (k - 1) ** 3 + 1.4 * (k - 1) ** 2, 0.001) * (since >= 0),) * 3
    for i, (ob, a, d, size) in enumerate(spikes):
        k = min(max((since - 0.14 - 0.025 * i) / 0.4, 0), 1)
        grow = max(1 + 2.9 * (k - 1) ** 3 + 1.9 * (k - 1) ** 2, 0.001)
        ob.location = (d * math.cos(a) * (0.55 + 0.45 * grow), 0, d * math.sin(a) * (0.55 + 0.45 * grow))
        ob.scale = [v * grow for v in size]
    sun.rotation_euler.y = -1.3 * float(1 - out_cubic((since - 0.1) / 1.3))
    key.data.energy, fill.data.energy, rim.data.energy = 60 + 980 * dawn, 90 + 130 * dawn, 500 + 700 * dawn
    air.inputs[0].default_value, air.inputs[1].default_value = colour("#7CC8F2"), 0.06 + 0.24 * dawn
    # Start close to the spark, pull back as the word is written, then settle.
    k = float(smooth(t / 2.5)) ** 0.9
    slow = 0.25 * max(t - 1.5, 0)
    at = Vector((2.9, -5.6, 2.5)).lerp(Vector((-4.1, -10.6, 0.8)), k) + Vector((0.12 * slow, 0.5 * slow, 0))
    to = Vector((2.5, 0, 2.2)).lerp(Vector((-0.2, 0, 1.74)), k)
    aim(camera, at, to)
    camera.data.lens = 30 + 22 * k
    camera.data.dof.focus_distance = (to - at).length
    scene.frame_set(f + 1)
    bpy.context.view_layer.update()
    seen = world_to_camera_view(scene, camera, SUN)
    beams.inputs["Sun Position"].default_value = (seen.x, seen.y)
    beams.inputs["Strength"].default_value = 0 if since < 0 else 0.2 + 0.85 * float(smooth(since / 0.2)) * math.exp(-max(since - 0.3, 0) * 1.6)
    scene.render.filepath = str(out / f"frame-{f + 1:04}.png")
    bpy.ops.render.render(write_still=True)
