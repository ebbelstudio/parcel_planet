"""Poses a figure of assets/models/chr in a clip of assets/anim/chr/clips.glb.

clips.glb holds the shared skeleton as plain nodes, each clip an action with
one slot per node. A bone takes the pose of its node at the chosen frame,
measured against the rest pose the file holds, so bone axes may differ."""
import json
import struct

import bpy
from mathutils import Matrix, Quaternion, Vector

_clip = {}


def _load(clips_path):
    if _clip:
        return _clip
    before = set(bpy.data.objects)
    acts = set(bpy.data.actions)
    bpy.ops.import_scene.gltf(filepath=clips_path)
    objs = [o for o in bpy.data.objects if o not in before]
    _clip["actions"] = {a.name: a for a in bpy.data.actions if a not in acts}
    _clip["nodes"] = {}
    for o in objs:
        _clip["nodes"][o.name.split(".")[0]] = o
        if o.animation_data:
            o.animation_data.action = None
        o.hide_render = True
    # the rest pose as the file's nodes hold it (glTF Y up to Blender Z up)
    b = open(clips_path, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    for nd in json.loads(b[20:20 + n])["nodes"]:
        o = _clip["nodes"].get(nd.get("name", ""))
        if o is None:
            continue
        x, y, z = nd.get("translation", [0, 0, 0])
        qx, qy, qz, qw = nd.get("rotation", [0, 0, 0, 1])
        sx, sy, sz = nd.get("scale", [1, 1, 1])
        o.rotation_mode = "QUATERNION"
        o.location = Vector((x, -z, y))
        o.rotation_quaternion = Quaternion((qw, qx, -qz, qy))
        o.scale = Vector((sx, sz, sy))
    bpy.context.view_layer.update()
    arm = _clip["nodes"]["Armature"]
    _clip["rest"] = {n: arm.matrix_world.inverted() @ o.matrix_world for n, o in _clip["nodes"].items()}
    return _clip


def _set_clip(act, frame):
    for n, o in _clip["nodes"].items():
        slot = next((s for s in act.slots if s.name_display == n), None)
        if slot is None:
            continue
        o.animation_data_create()
        o.animation_data.action = act
        o.animation_data.action_slot = slot
    bpy.context.scene.frame_set(frame)
    bpy.context.view_layer.update()


def pose(arm, clips_path, clip, t, rescale=False):
    """Poses armature `arm` like the skeleton of clips.glb in `clip` at `t`."""
    c = _load(clips_path)
    act = c["actions"][clip]
    f0, f1 = act.frame_range
    _set_clip(act, int(round(f0 + (f1 - f0) * t)))
    root = c["nodes"]["Armature"]
    now = {n: root.matrix_world.inverted() @ o.matrix_world for n, o in c["nodes"].items()}
    # bones from the root down, so parents are posed first
    order = []
    def walk(b):
        order.append(b)
        for ch in b.children:
            walk(ch)
    for b in arm.data.bones:
        if b.parent is None:
            walk(b)
    # a skeleton of another size (e.g. raw figures normalised to 2 m in
    # their own units): the clip's moves scaled by the ratio of hip heights
    hips = "mixamorig:Hips"
    k = 1.0
    if rescale and hips in now and hips in arm.data.bones:
        clip_h = c["rest"][hips].translation.length
        own_h = arm.data.bones[hips].matrix_local.translation.length
        if clip_h > 1e-6 and own_h > 1e-6:
            k = own_h / clip_h
    sc, inv = Matrix.Scale(k, 4), Matrix.Scale(1.0 / k, 4)
    now = {n: sc @ m @ inv for n, m in now.items()}
    rest = {n: sc @ m @ inv for n, m in c["rest"].items()}
    for b in order:
        if b.name not in now:
            continue
        corr = rest[b.name].inverted() @ b.matrix_local
        arm.pose.bones[b.name].matrix = now[b.name] @ corr
        bpy.context.view_layer.update()
    for o in c["nodes"].values():
        if o.animation_data:
            o.animation_data.action = None
