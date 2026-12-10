# A row of code-built houses with the camera and light of the street
# reference picture, beside that picture.
#
# blender -b -P tools/procgen-sheet/street_scene.py -- <out.png> <ref.jpg> <a.glb> <b.glb> ... [--az=-52] [--el=34] [--scale=1.0]
#
# The houses stand wall to wall along glTF +X in the given order (the first
# is nearest the camera, bottom left in the picture), fronts to glTF +Z onto
# a pavement and a street. Orthographic camera from the front left above,
# a warm sun from the front right, soft sky light. Writes the reference on
# the left and the render on the right, both at the reference's size.
import math
import sys

import bpy
import numpy as np
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
opts = dict(a[2:].split("=", 1) for a in argv if a.startswith("--"))
args = [a for a in argv if not a.startswith("--")]
out, ref, glbs = args[0], args[1], args[2:]
AZ = float(opts.get("az", "-52"))
EL = float(opts.get("el", "34"))
ZOOM = float(opts.get("scale", "1.0"))

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def load(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    objs = [o for o in bpy.data.objects if o not in before]
    return [o for o in objs if o.parent is None], [o for o in objs if o.type == "MESH"]


def bbox(meshes):
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


# glTF +X is Blender +X, glTF +Z (front) is Blender -Y
x = 0.0
all_meshes = []
fronts = []
for path in glbs:
    roots, meshes = load(path)
    lo, hi = bbox(meshes)
    w = hi.x - lo.x
    # party walls: the plot is the body between the walls; take the width
    # at the ground, not the overhangs
    for r in roots:
        r.location.x += x - lo.x
    bpy.context.view_layer.update()
    lo, hi = bbox(meshes)
    fronts.append(lo.y)
    all_meshes += meshes
    x += w
lo, hi = bbox(all_meshes)
front_y = min(fronts)


def plane(name, x0, x1, y0, y1, z, rgb):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [], [(0, 1, 2, 3)])
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*rgb, 1.0)
    mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)


def srgb(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)


# pavement in front of the houses, then the street
plane("pavement", lo.x - 30, hi.x + 30, front_y - 7.0, hi.y + 20, 0.0, srgb("#D9CFC2"))
plane("street", lo.x - 30, hi.x + 30, front_y - 40.0, front_y - 7.0, 0.02, srgb("#8A8780"))

world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (*srgb("#CFE3F0"), 1.0)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.75
scene.world = world
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy = 4.2
sun.data.color = srgb("#FFF1DC")
sun.data.angle = math.radians(3)
# from the front right above: fronts lit, the left ends in shade, shadows
# falling to the back left
sun.rotation_euler = (math.radians(48), 0.0, math.radians(28))
scene.collection.objects.link(sun)
for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
    try:
        scene.render.engine = engine
        break
    except TypeError:
        continue
try:
    scene.eevee.use_shadows = True
except AttributeError:
    pass
scene.render.resolution_x = 1024
scene.render.resolution_y = 1024
scene.view_settings.view_transform = "Standard"
scene.view_settings.look = "None"

center = Vector(((lo.x + hi.x) / 2, front_y + 2.0, (hi.z) * 0.42))
target = bpy.data.objects.new("target", None)
target.location = center
scene.collection.objects.link(target)
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
cam.data.type = "ORTHO"
cam.data.ortho_scale = (hi.x - lo.x) * 0.92 / ZOOM
cam.data.clip_end = 600.0
scene.collection.objects.link(cam)
scene.camera = cam
con = cam.constraints.new("TRACK_TO")
con.target = target
con.track_axis = "TRACK_NEGATIVE_Z"
con.up_axis = "UP_Y"
a, e = math.radians(AZ), math.radians(EL)
cam.location = center + Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e))) * 200.0

tmp = out + ".render.png"
scene.render.filepath = tmp
bpy.ops.render.render(write_still=True)


def pixels(path):
    img = bpy.data.images.load(path)
    if img.size[0] != 1024 or img.size[1] != 1024:
        img.scale(1024, 1024)
    p = np.empty(1024 * 1024 * 4, dtype=np.float32)
    img.pixels.foreach_get(p)
    bpy.data.images.remove(img)
    return p.reshape(1024, 1024, 4)


sheet = np.concatenate([pixels(ref), pixels(tmp)], axis=1)
img = bpy.data.images.new("sheet", sheet.shape[1], sheet.shape[0])
img.pixels.foreach_set(sheet.ravel())
img.filepath_raw = out
img.file_format = "PNG"
img.save()
print("wrote", out)
