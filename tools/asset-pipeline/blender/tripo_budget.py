# Reduces a Tripo model (already turned to +Z) to a triangle budget, keeping UVs.
#
#   Blender --background --python tools/asset-pipeline/blender/tripo_budget.py -- <in.glb> <out.glb> <triangles>
#
# Tripo delivers about 5,000 triangles whatever the request says; the game budgets
# are lower. Collapse decimation per mesh, each mesh keeping its share of the budget.
import sys

import bpy

argv = sys.argv[sys.argv.index("--") + 1:]
if len(argv) < 3:
    sys.exit("usage: tripo_budget.py -- <in.glb> <out.glb> <triangles>")
src, dst, budget = argv[0], argv[1], int(argv[2])

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]


def triangles(objs):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in objs)


before = triangles(meshes)
if before > budget:
    for o in meshes:
        bpy.context.view_layer.objects.active = o
        mod = o.modifiers.new("budget", "DECIMATE")
        mod.ratio = budget / before
        mod.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod.name)
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB")
print("TRIPO_BUDGET", before, triangles(meshes), dst)
