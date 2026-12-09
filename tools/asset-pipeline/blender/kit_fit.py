# Fits one module of the modular house kit to its grid cell.
#
#   Blender --background --python tools/asset-pipeline/blender/kit_fit.py -- <in.glb> <module id> [out dir]
#
# Reads the template assets/pipeline/models/<id>.json (block "kit") and
# assets/pipeline/kit.json (grid, colour roles). Writes <out>/<id>.glb and
# <out>/<id>.blend and prints one JSON line with what it measured.
#
# Result, in the frame of procgen::modkit (glTF: +Y up, +Z out of the house):
#   wall     x from -width/2 to +width/2 with flat side edges, y from 0 to the
#            module height, wall surface at z = 0, glass and doors at most
#            recess_m behind it
#   overlay  centred in x, its back on z = 0 (balcony, cornice)
#   roof     centred in x, its front on z = 0, body behind it (dormer)
# Every face gets the material role_<name> of the nearest role colour.
import json
import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
if len(argv) < 2:
    sys.exit("usage: kit_fit.py -- <in.glb> <module id> [out dir]")
src, module_id = argv[0], argv[1]
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
pipeline = os.path.join(REPO, "assets/pipeline")
with open(os.path.join(pipeline, "kit.json")) as fh:
    KIT = json.load(fh)
with open(os.path.join(pipeline, "models", module_id + ".json")) as fh:
    TEMPLATE = json.load(fh)
with open(os.path.join(pipeline, "palette.json")) as fh:
    PALETTE = {c["id"]: c["hex"] for c in json.load(fh)["colors"]}
out_dir = argv[2] if len(argv) > 2 else os.path.join(REPO, KIT["out_dir"])
os.makedirs(out_dir, exist_ok=True)

kind = TEMPLATE["kit"]["kind"]
W = KIT["grid_m"] * TEMPLATE["kit"]["cells"]
H = TEMPLATE["kit"]["height_m"]
SNAP = KIT["snap_m"]
RECESS = KIT["recess_m"]
BUDGET = TEMPLATE["triangles"][1]


def srgb(hex_):
    return tuple(int(hex_[i:i + 2], 16) / 255 for i in (1, 3, 5))


def to_srgb(c):
    return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055


def to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


ROLES = {name: srgb(PALETTE[color]) for name, color in KIT["roles"].items()}

# ---- load and join
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
if not meshes:
    sys.exit("no mesh in " + src)
for o in bpy.context.scene.objects:
    o.select_set(o.type == "MESH")
bpy.context.view_layer.objects.active = meshes[0]
if len(meshes) > 1:
    bpy.ops.object.join()
obj = bpy.context.view_layer.objects.active
bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
for o in list(bpy.context.scene.objects):
    if o != obj:
        bpy.data.objects.remove(o)
obj.name = module_id
mesh = obj.data


# ---- colour of every face, before the geometry changes
def sampler(mat):
    """Colour lookup of one material: its texture, else its base colour."""
    if mat and mat.use_nodes:
        for node in mat.node_tree.nodes:
            if node.type == "TEX_IMAGE" and node.image:
                img = node.image
                w, h, ch = img.size[0], img.size[1], img.channels
                px = list(img.pixels)
                # byte images hand out their stored sRGB values
                return lambda uv: tuple(px[(int(uv[1] % 1 * h) * w + int(uv[0] % 1 * w)) * ch + k] for k in range(3))
        for node in mat.node_tree.nodes:
            if node.type == "BSDF_PRINCIPLED":
                c = tuple(to_srgb(v) for v in node.inputs["Base Color"].default_value[:3])
                return lambda uv: c
    return lambda uv: ROLES["wall"]


samplers = [sampler(slot.material) for slot in obj.material_slots] or [sampler(None)]
bm = bmesh.new()
bm.from_mesh(mesh)
uv_layer = bm.loops.layers.uv.active
role_layer = bm.faces.layers.int.new("role")
names = list(ROLES)
for f in bm.faces:
    uv = Vector((0.0, 0.0))
    if uv_layer:
        for loop in f.loops:
            uv += loop[uv_layer].uv
        uv /= len(f.loops)
    c = samplers[min(f.material_index, len(samplers) - 1)](uv)
    f[role_layer] = min(range(len(names)), key=lambda i: sum((c[k] - ROLES[names[i]][k]) ** 2 for k in range(3)))


def bounds():
    xs, ys, zs = zip(*[v.co[:] for v in bm.verts])
    return (min(xs), min(ys), min(zs)), (max(xs), max(ys), max(zs))


# Blender frame after the import: x as in glTF, z up, the front looks to -y.
lo, hi = bounds()
size = [hi[k] - lo[k] for k in range(3)]
sx = (TEMPLATE["size_m"][0] or W) / size[0]
sz = H / size[2] if kind != "overlay" else sx
sy = math.sqrt(sx * sz)
for v in bm.verts:
    v.co = Vector(((v.co.x - (lo[0] + hi[0]) / 2) * sx, v.co.y * sy, (v.co.z - lo[2]) * sz))

# ---- where the wall surface lies
lo, hi = bounds()
if kind == "wall":
    # the depth at which most of the area that looks to the front lies
    # (area, area * depth) per 2 cm bin; the plane is the mean depth of the
    # winning bin, not its rounded key: the key is up to 1 cm off and the cut
    # below keeps only 5 mm behind the plane (a Tripo module lost its wall).
    bins = {}
    for f in bm.faces:
        if f.normal.y < -0.7:
            y, a = f.calc_center_median().y, f.calc_area()
            key = round(y / 0.02)
            area, moment = bins.get(key, (0.0, 0.0))
            bins[key] = (area + a, moment + a * y)
    if bins:
        area, moment = max(bins.values())
        plane = moment / area
    else:
        plane = hi[1]
elif kind == "overlay":
    plane = hi[1]
else:
    plane = lo[1]
for v in bm.verts:
    v.co.y -= plane


def cut(co, no):
    """Removes everything on the side `no` points to."""
    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-5, plane_co=co, plane_no=no, clear_outer=True)


def snap():
    for v in bm.verts:
        for edge in (-W / 2, W / 2):
            if abs(v.co.x - edge) < SNAP:
                v.co.x = edge
        if kind == "wall":
            if v.co.z < SNAP:
                v.co.z = 0.0
            if v.co.z > H - SNAP:
                v.co.z = H
            v.co.y = min(v.co.y, RECESS)
        # decimation may push a vertex out of the cell again
        if kind != "roof":
            v.co.x = max(-W / 2, min(W / 2, v.co.x))


if kind == "wall":
    # glass and doors may lie up to RECESS behind the wall surface; nothing
    # reaches further back, and the wall itself becomes one flat surface
    cut(Vector((0, RECESS, 0)), Vector((0, 1, 0)))
    for v in bm.verts:
        if abs(v.co.y) < 0.02:
            v.co.y = 0.0
if kind != "roof":
    cut(Vector((W / 2, 0, 0)), Vector((1, 0, 0)))
    cut(Vector((-W / 2, 0, 0)), Vector((-1, 0, 0)))
    # Bauraster: a module fills its cells from east to west. Parts that stuck out
    # past the wall (a canopy, a step) set the scale above, so the wall itself
    # may end short of an edge; stretch it onto the cell (round shapes are roofs).
    lo, hi = bounds()
    if hi[0] - lo[0] > W * 0.9:
        for v in bm.verts:
            v.co.x = (v.co.x - (lo[0] + hi[0]) / 2) * W / (hi[0] - lo[0])
snap()
bmesh.ops.triangulate(bm, faces=bm.faces[:])
bm.to_mesh(mesh)
bm.free()

# ---- triangle budget
if len(mesh.polygons) > BUDGET:
    # flat areas first: they give up triangles without changing the shape
    planar = obj.modifiers.new("planar", "DECIMATE")
    planar.decimate_type = "DISSOLVE"
    planar.angle_limit = math.radians(8)
    planar.delimit = {"NORMAL"}
    bpy.ops.object.modifier_apply(modifier=planar.name)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.to_mesh(mesh)
    bm.free()
if len(mesh.polygons) > BUDGET:
    mod = obj.modifiers.new("budget", "DECIMATE")
    mod.ratio = BUDGET / len(mesh.polygons)
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    snap()
    bm.to_mesh(mesh)
    bm.free()

# ---- one material per colour role
role_attr = mesh.attributes.get("role")
face_roles = [d.value for d in role_attr.data] if role_attr else [0] * len(mesh.polygons)
mesh.materials.clear()
used = sorted(set(face_roles))
for i in used:
    mat = bpy.data.materials.new("role_" + names[i])
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*[to_linear(c) for c in ROLES[names[i]]], 1.0)
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Metallic"].default_value = 0.0
    mesh.materials.append(mat)
for poly, role in zip(mesh.polygons, face_roles):
    poly.material_index = used.index(role)
    poly.use_smooth = False
if role_attr:
    mesh.attributes.remove(role_attr)
for layer in list(mesh.uv_layers):
    mesh.uv_layers.remove(layer)
mesh.update()

# ---- write
obj.select_set(True)
glb = os.path.join(out_dir, module_id + ".glb")
bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", use_selection=True, export_apply=True, export_yup=True)
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out_dir, module_id + ".blend"), check_existing=False)

xs, ys, zs = zip(*[v.co[:] for v in mesh.vertices])
print("KIT_FIT " + json.dumps({
    "id": module_id,
    "kind": kind,
    "triangles": len(mesh.polygons),
    # glTF frame: x, y up, z out of the house
    "min": [round(min(xs), 4), round(min(zs), 4), round(-max(ys), 4)],
    "max": [round(max(xs), 4), round(max(zs), 4), round(-min(ys), 4)],
    "roles": [names[i] for i in used],
    "glb": glb,
}))
