"""Prepares a figure rigged by Tripo (Mixamo bone names) for the clip pipeline:
turns it to face +Z of glTF, folds the finger bones into the hands so the skeleton has
the bones of the shared clips, scales it to the height all rigs share (the clips hold
the hips at the reference height), thins the mesh to the triangle budget and writes a
plain GLB with the armature object named Armature.
Usage: blender --background --python tripo_rig_fit.py -- <in.glb> <out.glb> <triangles> <rig height m>"""
import bpy, sys, math, re
src, dst, budget, rig_height = sys.argv[sys.argv.index("--") + 1:][:4]
budget, rig_height = int(budget), float(rig_height)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
# the importer adds an icosphere as bone shape: only skinned meshes count
for o in [o for o in bpy.data.objects if o.type == 'MESH' and o.parent != arm]:
    bpy.data.objects.remove(o)
meshes = [o for o in bpy.data.objects if o.type == 'MESH']
arm.name = 'Armature'
# Tripo figures look along +X of Blender; the game's look along -Y (glTF +Z)
left = arm.matrix_world @ arm.data.bones['mixamorig:LeftArm'].head_local
right = arm.matrix_world @ arm.data.bones['mixamorig:RightArm'].head_local
side = (left - right).normalized()           # must become +X
turn = math.atan2(side.y, side.x)
for o in [arm] + [m for m in meshes if m.parent is None]:
    o.rotation_mode = 'XYZ'
    o.rotation_euler.z -= turn
zs = [(m.matrix_world @ v.co).z for m in meshes for v in m.data.vertices]
grow = rig_height / (max(zs) - min(zs))
for o in [arm] + [m for m in meshes if m.parent is None]:
    o.scale = [s * grow for s in o.scale]
    o.location = [c * grow for c in o.location]
bpy.ops.object.select_all(action='SELECT')
bpy.context.view_layer.objects.active = arm
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
finger = re.compile(r'mixamorig:(Left|Right)Hand(Thumb|Index|Middle|Ring|Pinky)\d')
for m in meshes:
    for g in list(m.vertex_groups):
        f = finger.match(g.name)
        if not f:
            continue
        hand = m.vertex_groups.get(f'mixamorig:{f.group(1)}Hand') or m.vertex_groups.new(name=f'mixamorig:{f.group(1)}Hand')
        for v in m.data.vertices:
            for e in v.groups:
                if e.group == g.index and e.weight > 0:
                    hand.add([v.index], e.weight, 'ADD')
        m.vertex_groups.remove(g)
bpy.ops.object.select_all(action='DESELECT')
arm.select_set(True)
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode='EDIT')
eb = arm.data.edit_bones
for sideName in ('Left', 'Right'):
    hand = eb[f'mixamorig:{sideName}Hand']
    tip = eb.get(f'mixamorig:{sideName}HandMiddle4')
    for b in [b for b in eb if finger.match(b.name) and b.name.startswith(f'mixamorig:{sideName}') and b != tip]:
        eb.remove(b)
    if tip:
        tip.parent = hand
        tip.use_connect = False
bpy.ops.object.mode_set(mode='OBJECT')
total = sum(len(p.vertices) - 2 for m in meshes for p in m.data.polygons)
if total > budget:
    for m in meshes:
        d = m.modifiers.new('budget', 'DECIMATE')
        d.ratio = budget / total
        bpy.context.view_layer.objects.active = m
        m.modifiers.move(len(m.modifiers) - 1, 0)     # before the armature
        bpy.ops.object.modifier_apply(modifier='budget')
tris = sum(len(p.vertices) - 2 for m in meshes for p in m.data.polygons)
bones = sorted(b.name for b in arm.data.bones)
print('RIG_FIT', tris, len(bones))
bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB', export_animations=False, export_yup=True)
