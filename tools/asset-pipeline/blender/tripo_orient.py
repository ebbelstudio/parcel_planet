# Turns a Tripo model so its front looks to glTF +Z like every other model.
#
#   Blender --background --python tools/asset-pipeline/blender/tripo_orient.py -- <in.glb> <out.glb> [front]
#
# Tripo Studio delivers models whose front looks to +X (glTF and Blender alike);
# front names another axis (+x, -x, -z) if a model comes out differently.
# Tripo GLBs use EXT_meshopt_compression; Blender reads it, the Node tools do not.
import math
import sys

import bpy
from mathutils import Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
if len(argv) < 2:
    sys.exit("usage: tripo_orient.py -- <in.glb> <out.glb> [front]")
src, dst = argv[0], argv[1]
front = argv[2] if len(argv) > 2 else "+x"
# Blender frame: glTF +X = +x, glTF +Z (front) = -y; turn about z
TURN = {"+x": -90, "-x": 90, "-z": 180, "+z": 0}
if front not in TURN:
    sys.exit("front must be one of " + ", ".join(TURN))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
turn = Matrix.Rotation(math.radians(TURN[front]), 4, "Z")
for o in bpy.context.scene.objects:
    if o.parent is None:
        o.matrix_world = turn @ o.matrix_world
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB")
print("TRIPO_ORIENT", dst)
