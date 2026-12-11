# Four views of a code-built house beside its references, without a window.
#
# blender -b -P tools/procgen-sheet/house_views.py -- <out_dir> <name> <code.glb> [--tripo=<glb>] [--ref=<prefix>]
#
# Renders the code house and, if given, the Tripo model (scaled to the same
# height, same camera) from the front, at an angle from the front left
# above, from the side and from the back, and writes per view
# <out_dir>/<name>-<view>.png: the Firefly view (<prefix>-<n>-<view>.jpg)
# on the left if given, the Tripo model in the middle, the code house on the
# right. Models: glTF frame, +Y up, front to +Z, pivot bottom centre.
import math
import sys

import bpy
import numpy as np
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
out_dir, name, code = argv[0], argv[1], argv[2]
opts = dict(a[2:].split("=", 1) for a in argv[3:] if a.startswith("--"))
SIZE = int(opts.get("size", "768"))
VIEWS = [("1-vorne", 0.0, 15.0), ("2-schraeg", 40.0, 33.0), ("3-seite", -90.0, 10.0), ("4-hinten", 180.0, 12.0)]

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    objs = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in objs if o.type == "MESH"]
    return objs, meshes


def bbox(meshes):
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


code_objs, code_meshes = load(code)
clo, chi = bbox(code_meshes)
models = [("code", code_objs)]
if "tripo" in opts:
    t_objs, t_meshes = load(opts["tripo"])
    roots = [o for o in t_objs if o.parent is None]
    tlo, thi = bbox(t_meshes)
    s = (chi.z - clo.z) / max(thi.z - tlo.z, 1e-6)
    for r in roots:
        r.scale = r.scale * s
    bpy.context.view_layer.update()
    tlo, thi = bbox(t_meshes)
    # stand it on the ground at the same pivot
    for r in roots:
        r.location.z -= tlo.z
    bpy.context.view_layer.update()
    models.insert(0, ("tripo", t_objs))
    lo, hi = bbox(code_meshes + t_meshes)
else:
    lo, hi = clo, chi

# light grey world, a sun with soft shadows
world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.78, 0.8, 0.83, 1.0)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.9
scene.world = world
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy = 3.2
sun.data.angle = math.radians(8)
sun.rotation_euler = (math.radians(50), math.radians(-12), math.radians(-35))
scene.collection.objects.link(sun)
for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
    try:
        scene.render.engine = engine
        break
    except TypeError:
        continue
scene.render.resolution_x = SIZE
scene.render.resolution_y = SIZE
scene.render.film_transparent = False
scene.view_settings.view_transform = "Standard"

center = (lo + hi) / 2
target = bpy.data.objects.new("target", None)
target.location = center
scene.collection.objects.link(target)
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
cam.data.type = "ORTHO"
scene.collection.objects.link(cam)
scene.camera = cam
con = cam.constraints.new("TRACK_TO")
con.target = target
con.track_axis = "TRACK_NEGATIVE_Z"
con.up_axis = "UP_Y"
size = hi - lo
cam.data.ortho_scale = max(size.z, math.hypot(size.x, size.y)) * 1.12


def render(path, az, el):
    # glTF +Z (front) is Blender -Y; azimuth turns towards glTF +X (Blender +X)
    a, e = math.radians(az), math.radians(el)
    d = 100.0
    cam.location = center + Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e))) * d
    cam.data.clip_end = 400.0
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def pixels(path):
    img = bpy.data.images.load(path)
    if img.size[0] != SIZE or img.size[1] != SIZE:
        img.scale(SIZE, SIZE)
    a = np.empty(SIZE * SIZE * 4, dtype=np.float32)
    img.pixels.foreach_get(a)
    bpy.data.images.remove(img)
    return a.reshape(SIZE, SIZE, 4)


for view, az, el in VIEWS:
    panels = []
    ref = opts.get("ref")
    if ref:
        panels.append(pixels(f"{ref}-{view}.jpg"))
    for label, objs in models:
        for other, oo in models:
            for o in oo:
                o.hide_render = other != label
        tmp = f"{out_dir}/.{name}-{view}-{label}.png"
        render(tmp, az, el)
        panels.append(pixels(tmp))
    sheet = np.concatenate(panels, axis=1)
    img = bpy.data.images.new(f"{name}-{view}", sheet.shape[1], sheet.shape[0])
    img.pixels.foreach_set(sheet.ravel())
    img.filepath_raw = f"{out_dir}/{name}-{view}.png"
    img.file_format = "PNG"
    img.save()
    print("wrote", img.filepath_raw)
