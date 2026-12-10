# Reduces a Tripo model (already turned to +Z) to a triangle budget, keeping UVs.
#
#   Blender --background --python tools/asset-pipeline/blender/tripo_budget.py -- <in.glb> <out.glb> <triangles> [plate]
#
# Tripo delivers about 5,000 triangles whatever the request says; the game budgets
# are lower. Flat areas are dissolved first (no change of shape), the rest is
# collapsed. `plate` removes the shadow plate Tripo sometimes puts under a model:
# flat faces lying on the ground.
import math
import sys

import bmesh
import bpy

argv = sys.argv[sys.argv.index("--") + 1:]
if len(argv) < 3:
    sys.exit("usage: tripo_budget.py -- <in.glb> <out.glb> <triangles> [plate]")
src, dst, budget = argv[0], argv[1], int(argv[2])
plate = "plate" in argv[3:]

bpy.ops.wm.read_factory_settings(use_empty=True)
# welded vertices: without them every UV seam tears open when edges collapse
bpy.ops.import_scene.gltf(filepath=src, merge_vertices=True)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]


def triangles(objs):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in objs)


before = triangles(meshes)
if plate:
    zs = [(o.matrix_world @ v.co).z for o in meshes for v in o.data.vertices]
    floor, height = min(zs), max(zs) - min(zs)
    for o in meshes:
        bm = bmesh.new()
        bm.from_mesh(o.data)
        up = o.matrix_world.to_3x3()
        flat = [f for f in bm.faces
                if abs((up @ f.normal).normalized().z) > 0.8
                and all((o.matrix_world @ v.co).z < floor + 0.11 * height for v in f.verts)]
        bmesh.ops.delete(bm, geom=flat, context="FACES")
        # what hung on the plate only (its rim) is now a thin part of its own
        seen, thin = set(), [v for v in bm.verts if not v.link_faces]
        for v in bm.verts:
            if v in seen or not v.link_faces:
                continue
            part, stack = [], [v]
            seen.add(v)
            while stack:
                a = stack.pop()
                part.append(a)
                for e in a.link_edges:
                    b = e.other_vert(a)
                    if b not in seen:
                        seen.add(b)
                        stack.append(b)
            zs = [(o.matrix_world @ a.co).z for a in part]
            if max(zs) < floor + 0.11 * height:
                thin.extend(part)
        bmesh.ops.delete(bm, geom=thin, context="VERTS")
        bm.to_mesh(o.data)
        bm.free()

for o in meshes:
    bpy.context.view_layer.objects.active = o
    planar = o.modifiers.new("planar", "DECIMATE")
    planar.decimate_type = "DISSOLVE"
    planar.angle_limit = math.radians(4.0)
    planar.delimit = {"UV"}
    bpy.ops.object.modifier_apply(modifier=planar.name)
    tri = o.modifiers.new("tri", "TRIANGULATE")
    bpy.ops.object.modifier_apply(modifier=tri.name)
mid = triangles(meshes)
if mid > budget:
    for o in meshes:
        bpy.context.view_layer.objects.active = o
        mod = o.modifiers.new("budget", "DECIMATE")
        mod.ratio = budget / mid
        mod.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod.name)
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB")
print("TRIPO_BUDGET", before, triangles(meshes), dst, "planar", mid)
