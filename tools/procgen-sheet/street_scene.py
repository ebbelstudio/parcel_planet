# A street scene of game models with the camera and light of a reference
# picture, rendered without a window and put beside that picture.
#
# blender -b -P tools/procgen-sheet/street_scene.py -- <out.png> <ref.jpg> <scene.json> <houses_dir> <props_dir> <models_dir>
#
# scene.json (tools/procgen-sheet/scenes/): the row of houses (`houses`,
# wall to wall from x = 0, fronts at z = 0), the houses across the street
# (`opposite`, fronts towards the row at `opposite_z`), ground plates
# (`ground`) and models (`objects`). x runs along the row, z out from the
# fronts; yaw 0 turns a model's front (glTF +Z) to +z, 90 to +x. Writes the
# reference on the left and the render on the right at the reference's
# size, and the render alone beside it (<out>.render.png).
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1:]
out, ref, scene_path, houses_dir, props_dir, models_dir = argv[:6]
S = json.load(open(scene_path))
CAM = S["camera"]
SIZE = int(S.get("size", 1024))

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def srgb(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in c)


def bbox(meshes):
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    return lo, hi


def solid_z(meshes):
    """Lowest and highest z of the evaluated meshes, ignoring stray
    vertices (raw figures carry a few far outside the body)."""
    dg = bpy.context.evaluated_depsgraph_get()
    zs = []
    for m in meshes:
        e = m.evaluated_get(dg)
        me = e.to_mesh()
        zs.extend((m.matrix_world @ v.co).z for v in me.vertices)
        e.to_mesh_clear()
    zs.sort()
    k = max(1, len(zs) // 500)
    return zs[k], zs[-k - 1]


cache = {}


def vertex_shade(meshes):
    """Multiply the base colour by the mesh's COLOR_0 (the soft shading baked
    into procgen houses), as the client does; the importer leaves it unused."""
    done = set()
    for o in meshes:
        attrs = getattr(o.data, "color_attributes", None)
        if not attrs or len(attrs) == 0:
            continue
        name = attrs[0].name
        for slot in o.material_slots:
            mat = slot.material
            if mat is None or mat.name in done or not mat.use_nodes:
                continue
            done.add(mat.name)
            nt = mat.node_tree
            bsdf = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
            if bsdf is None:
                continue
            base = bsdf.inputs["Base Color"]
            col = nt.nodes.new("ShaderNodeVertexColor")
            col.layer_name = name
            mix = nt.nodes.new("ShaderNodeMix")
            mix.data_type = "RGBA"
            mix.blend_type = "MULTIPLY"
            mix.inputs["Factor"].default_value = 1.0
            if base.links:
                nt.links.new(base.links[0].from_socket, mix.inputs["A"])
            else:
                mix.inputs["A"].default_value = base.default_value
            nt.links.new(col.outputs["Color"], mix.inputs["B"])
            nt.links.new(mix.outputs["Result"], base)


def load(path):
    """Roots and meshes of a fresh copy of the glTF at `path`."""
    if path not in cache:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=path)
        objs = [o for o in bpy.data.objects if o not in before]
        # the pose as imported, for later copies (the first copy is moved)
        cache[path] = [(o, o.matrix_basis.copy()) for o in objs]
        vertex_shade([o for o in objs if o.type == "MESH"])
        return [o for o in objs if o.parent is None], [o for o in objs if o.type == "MESH"]
    src = cache[path]
    copies = {}
    for o, basis in src:
        c = o.copy()
        c.matrix_basis = basis
        scene.collection.objects.link(c)
        copies[o] = c
    for o, c in copies.items():
        if o.parent in copies:
            c.parent = copies[o.parent]
    objs = list(copies.values())
    return [o for o in objs if o.parent is None], [o for o in objs if o.type == "MESH"]


def place(path, x, z, yaw=0.0, y=0.0, align_left=False, scale=1.0):
    """Scene (x, z) is Blender (x, -z); the glTF importer has already turned
    glTF +Z (front) to Blender -Y, which is scene +z."""
    roots, meshes = load(path)
    for r in roots:
        r.rotation_mode = "XYZ"
        r.rotation_euler.z += math.radians(yaw)
        r.scale = r.scale * scale
        r.location = Vector((x, -z, y)) + r.location
    bpy.context.view_layer.update()
    if align_left:
        lo, _ = bbox(meshes)
        for r in roots:
            r.location.x += x - lo.x
        bpy.context.view_layer.update()
    return meshes


def model_path(name):
    kind, ident = name.split(":", 1)
    # 'file:' an absolute path, e.g. raw figures under the main folder's
    # assets/raw that are not in git yet
    return {"props": f"{props_dir}/{ident}.glb", "asset": f"{models_dir}/{ident}", "house": f"{houses_dir}/{ident}.glb", "file": ident}[kind]


def house(hid, x, z, yaw, y=0.0):
    """House `hid` with the left end of its footprint (seen from the street)
    at `x` and its front at `z`; yaw 180 turns it to face -z."""
    fp = json.load(open(f"{houses_dir}/{hid}.json"))
    w, d = fp["w"], fp["d"]
    sgn = 1.0 if yaw == 0 else -1.0
    # the pivot is the footprint's centre
    place(model_path(f"house:{hid}"), x + w / 2.0, z - sgn * d / 2.0, yaw, y=y)
    return w


x = 0.0
for hid in S["houses"]:
    x += house(hid, x, 0.0, 0.0)
for h in S.get("opposite", []):
    # `y` sinks a house so that only its roof shows, as lower houses would
    house(h["id"], h["x"], S["opposite_z"], 180.0, h.get("y", 0.0))

for g in S.get("ground", []):
    x0, z0, x1, z1 = g["rect"]
    y = g.get("y", 0.0)
    mesh = bpy.data.meshes.new("g")
    mesh.from_pydata([(x0, -z0, y), (x1, -z0, y), (x1, -z1, y), (x0, -z1, y)], [], [(0, 3, 2, 1)])
    mat = bpy.data.materials.new("g")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*srgb(g["color"]), 1.0)
    bsdf.inputs["Roughness"].default_value = 0.95
    mesh.materials.append(mat)
    obj = bpy.data.objects.new("g", mesh)
    scene.collection.objects.link(obj)

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cobble_probe  # noqa: E402
import figure_pose  # noqa: E402

# `cobble_probe`: scene-local cobbles as geometry (see cobble_probe.py)
probe_tris = 0
for spec in S.get("cobble_probe", []):
    verts, faces, cols = cobble_probe.stones(spec)
    mesh = bpy.data.meshes.new("cobbles")
    mesh.from_pydata(verts, [], faces)
    for hexc in spec["colors"]:
        mat = bpy.data.materials.new("cobble")
        mat.use_nodes = True
        bsdf = mat.node_tree.nodes["Principled BSDF"]
        bsdf.inputs["Base Color"].default_value = (*srgb(hexc), 1.0)
        bsdf.inputs["Roughness"].default_value = 0.8
        mesh.materials.append(mat)
    for poly, ci in zip(mesh.polygons, cols):
        poly.material_index = ci
    obj = bpy.data.objects.new("cobbles", mesh)
    scene.collection.objects.link(obj)
    probe_tris += 2 * len(faces)
if probe_tris:
    print(f"cobble probe: {probe_tris} triangles")



def pose(meshes, clip, t, lift, clips, rescale):
    """Puts the figure of `meshes` into clip `clip` at `t` (0..1 of its
    length) and lifts it by `lift` as the game does; returns the armature."""
    arm = None
    for m in meshes:
        for mod in m.modifiers:
            if mod.type == "ARMATURE" and mod.object:
                arm = mod.object
    if arm is None:
        return None
    figure_pose.pose(arm, clips, clip, t, rescale)
    root = arm
    while root.parent:
        root = root.parent
    root.location.z += lift
    bpy.context.view_layer.update()
    return arm


def hands(arm):
    """World point between the two hands of `arm`."""
    pts = [arm.matrix_world @ arm.pose.bones[f"mixamorig:{s}Hand"].head for s in ("Left", "Right")]
    return (pts[0] + pts[1]) / 2.0


def chain(o):
    """`o` and its parents."""
    while o is not None:
        yield o
        o = o.parent


posed = []
missing = []
for o in S.get("objects", []):
    p = model_path(o["model"])
    if not os.path.exists(p):
        missing.append(o["model"])
        continue
    meshes = place(p, o["x"], o["z"], o.get("yaw", 0.0), o.get("y", 0.0), scale=o.get("scale", 1.0))
    # `height` scales a model so its meshes stand this tall (raw figures
    # come normalised to another height)
    if o.get("height"):
        # every root of the import, the armature of a skinned mesh included,
        # under one empty that is scaled, so mesh and skeleton stay together
        roots = set()
        for m in meshes:
            for x in [m] + [md.object for md in m.modifiers if md.type == "ARMATURE" and md.object]:
                while x.parent:
                    x = x.parent
                roots.add(x)
        pivot = bpy.data.objects.new("height_pivot", None)
        bpy.context.scene.collection.objects.link(pivot)
        pivot.location = Vector((o["x"], -o["z"], 0.0))
        bpy.context.view_layer.update()
        for r in roots:
            mw = r.matrix_world.copy()
            r.parent = pivot
            r.matrix_world = mw
        lo, hi = solid_z(meshes)
        pivot.scale *= o["height"] / (hi - lo)
        bpy.context.view_layer.update()
        lo, _ = solid_z(meshes)
        pivot.location.z += o.get("y", 0.0) - lo
        bpy.context.view_layer.update()
    # `pose` shows a figure in a clip of the game, e.g. carrying a box
    if o.get("pose"):
        ident = os.path.basename(p).rsplit("_v", 1)[0]
        # clips and lifts of the checkout the model comes from (figures of
        # another worktree before they are in main)
        anim = f"{models_dir}/../anim/chr"
        if "/assets/models/" in p:
            anim = p.split("/assets/models/")[0] + "/assets/anim/chr"
        lift = json.load(open(f"{anim}/clips.json"))["lift_m"].get(ident, 0.0)
        # a figure scaled to a height (raw files) gets the clip's moves
        # scaled by its hips; game figures are lifted as the game does
        arm = pose(meshes, o["pose"]["clip"], o["pose"].get("t", 0.25), lift, f"{anim}/clips.glb", bool(o.get("height")))
        posed.append((o, arm))
        # `seat` [x, z]: moves a seated figure so its hips sit over that point
        if arm is not None and o["pose"].get("seat"):
            sx, sz = o["pose"]["seat"]
            hip = arm.matrix_world @ arm.pose.bones["mixamorig:Hips"].head
            root = arm
            while root.parent:
                root = root.parent
            root.location.x += sx - hip.x
            root.location.y += -sz - hip.y
            bpy.context.view_layer.update()
    # `carry` rests a parcel on the forearms of the figure posed just before,
    # against its chest, as the couriers of the reference hold theirs;
    # `carry: {"size": m}` scales the parcel to that largest side first
    if o.get("carry") and posed and posed[-1][1] is not None:
        arm = posed[-1][1]
        c = hands(arm)
        chest = arm.matrix_world @ arm.pose.bones["mixamorig:Spine2"].head
        root_obj = meshes[0]
        while root_obj.parent:
            root_obj = root_obj.parent
        size = o["carry"].get("size") if isinstance(o["carry"], dict) else None
        if size:
            lo, hi = bbox(meshes)
            root_obj.scale *= size / max(hi - lo)
            bpy.context.view_layer.update()
        lo, hi = bbox(meshes)
        mid = (lo + hi) / 2.0
        half = (hi - lo) / 2.0
        # towards the body until the parcel's back touches the chest
        flat = Vector((c.x - chest.x, c.y - chest.y, 0.0))
        reach = flat.length
        d = flat.normalized() if reach > 1e-6 else Vector((0.0, 0.0, 0.0))
        depth = abs(d.x) * half.x + abs(d.y) * half.y
        target = Vector((chest.x, chest.y, 0.0)) + d * (depth + 0.08)
        root_obj.location += Vector((target.x - mid.x, target.y - mid.y, (c.z - 0.06 + half.z) - mid.z))
        bpy.context.view_layer.update()
    # `hold: {"bone": "RightHand", "offset": [side, up, front]}` puts a
    # handheld piece (cup, courier bag) with its middle at that bone of the
    # figure posed just before; the offset is metres in the figure's own
    # frame (side +x = towards its left hand, front = where it looks)
    if o.get("hold") and posed and posed[-1][1] is not None:
        arm = posed[-1][1]
        h = o["hold"]
        at = arm.matrix_world @ arm.pose.bones[f"mixamorig:{h['bone']}"].head
        yaw = math.radians(posed[-1][0].get("yaw", 0.0))
        side, up, front = h.get("offset", [0.0, 0.0, 0.0])
        # figure front is scene +z turned by yaw; scene z is Blender -y
        fx, fz = math.sin(yaw), math.cos(yaw)
        sx, sz = fz, -fx
        target = at + Vector((side * sx + front * fx, -(side * sz + front * fz), up))
        root_obj = meshes[0]
        while root_obj.parent:
            root_obj = root_obj.parent
        lo, hi = bbox(meshes)
        root_obj.location += target - (lo + hi) / 2.0
        bpy.context.view_layer.update()
    # `doors: "open"` swings the doors of assets/pipeline/doors.json as the
    # game does: rotation about the node's up axis = -side x open_deg
    if o.get("doors") == "open":
        ident = os.path.basename(p)
        table = json.load(open(f"{models_dir}/../pipeline/doors.json"))["vehicles"]
        for v in table:
            if ident.startswith(v["prefix"]):
                for dr in v["doors"]:
                    found = {r for m in meshes for r in chain(m) if r.name.split(".")[0] == dr["node"]}
                    for r in found:
                        r.matrix_basis = r.matrix_basis @ Matrix.Rotation(math.radians(-dr["side"] * dr["open_deg"]), 4, "Z")
        bpy.context.view_layer.update()
    # `nodes` swings named nodes about their own up axis (glTF Y), e.g. open
    # cargo doors {"cargo_l": 110, "cargo_r": -110} (assets/pipeline/doors.json)
    for name, deg in o.get("nodes", {}).items():
        for m in meshes:
            if m.name.split(".")[0] == name:
                m.matrix_basis = m.matrix_basis @ Matrix.Rotation(math.radians(deg), 4, "Z")
    # firm colour slots: the game paints them per firm at run time
    if o.get("firm"):
        for m in meshes:
            for slot in m.material_slots:
                if slot.material and slot.material.name.startswith("firm_"):
                    mat = slot.material.copy()
                    bsdf = mat.node_tree.nodes.get("Principled BSDF") if mat.use_nodes else None
                    if bsdf:
                        bsdf.inputs["Base Color"].default_value = (*srgb(o["firm"]), 1.0)
                    slot.link = "OBJECT"
                    slot.material = mat

# light: warm sun from the front right above, cool soft sky
world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (*srgb(S.get("sky", "#CFE3F0")), 1.0)
world.node_tree.nodes["Background"].inputs[1].default_value = S.get("sky_strength", 0.7)
scene.world = world
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy = S.get("sun_energy", 4.0)
sun.data.color = srgb(S.get("sun_color", "#FFF1DC"))
sun.data.angle = math.radians(S.get("sun_angle", 2))
el, az = S.get("sun", [48, 28])
sun.rotation_euler = (math.radians(el), 0.0, math.radians(az))
scene.collection.objects.link(sun)
# fill: a warm light without shadows from the side away from the sun,
# shining upward at `fill_rise` degrees (light thrown back by the sunlit
# paving), as the game client's fill light (daylight::fill_rotation)
if S.get("fill_energy", 0.0) > 0.0:
    fill = bpy.data.objects.new("fill", bpy.data.lights.new("fill", "SUN"))
    fill.data.energy = S["fill_energy"]
    fill.data.color = srgb(S.get("fill_color", "#D8CEC6"))
    fill.data.use_shadow = False
    fill.rotation_euler = (-math.radians(90.0 + S.get("fill_rise", 15.0)), 0.0, math.radians(az))
    scene.collection.objects.link(fill)
for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
    try:
        scene.render.engine = engine
        break
    except TypeError:
        continue
# ambient occlusion in corners and reveals: Eevee's fast GI (screen-space
# horizon scan) where the build has it
ee = getattr(scene, "eevee", None)
for key, value in (("use_fast_gi", S.get("fast_gi", True)), ("fast_gi_distance", S.get("ao_distance", 1.5)), ("use_shadows", True), ("shadow_ray_count", 3), ("shadow_step_count", 12)):
    if ee is not None and hasattr(ee, key):
        setattr(ee, key, value)
# texture filtering as in the client (mipmaps, 16x anisotropic, linear);
# the film filter at 1 px so joints are not blurred beyond what the GPU does
prefs = bpy.context.preferences.system
for key, value in (("use_mipmaps", True), ("anisotropic_filter", "FILTER_16")):
    if hasattr(prefs, key):
        setattr(prefs, key, value)
if ee is not None and hasattr(ee, "filter_size"):
    ee.filter_size = S.get("filter_size", 1.0)
for img_node in (n for mat in bpy.data.materials if mat.use_nodes for n in mat.node_tree.nodes if n.type == "TEX_IMAGE"):
    img_node.interpolation = "Linear"
scene.render.resolution_x = SIZE
scene.render.resolution_y = SIZE
scene.view_settings.view_transform = S.get("view_transform", "Standard")
scene.view_settings.exposure = S.get("exposure", 0.0)
try:
    scene.view_settings.look = S.get("look", "None")
except TypeError:
    pass

fx, fz = CAM["focus"]
center = Vector((fx, -fz, CAM.get("height", 6.0)))
target = bpy.data.objects.new("target", None)
target.location = center
scene.collection.objects.link(target)
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
cam.data.type = "ORTHO"
cam.data.ortho_scale = CAM["ortho"]
cam.data.clip_end = 800.0
scene.collection.objects.link(cam)
scene.camera = cam
con = cam.constraints.new("TRACK_TO")
con.target = target
con.track_axis = "TRACK_NEGATIVE_Z"
con.up_axis = "UP_Y"
a, e = math.radians(CAM["az"]), math.radians(CAM["el"])
cam.location = center + Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e))) * 300.0

tmp = out[:-4] + ".render.png"
scene.render.filepath = tmp
bpy.ops.render.render(write_still=True)


def pixels(path):
    img = bpy.data.images.load(path)
    if img.size[0] != SIZE or img.size[1] != SIZE:
        img.scale(SIZE, SIZE)
    p = np.empty(SIZE * SIZE * 4, dtype=np.float32)
    img.pixels.foreach_get(p)
    bpy.data.images.remove(img)
    return p.reshape(SIZE, SIZE, 4)


sheet = np.concatenate([pixels(ref), pixels(tmp)], axis=1)
img = bpy.data.images.new("sheet", sheet.shape[1], sheet.shape[0])
img.pixels.foreach_set(sheet.ravel())
img.filepath_raw = out
img.file_format = "PNG"
img.save()
if missing:
    print("missing models:", ", ".join(sorted(set(missing))))
print("wrote", out)
