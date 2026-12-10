"""Rigid A-pose of a Tripo-rigged figure for a new reference image: faces that belong to an
arm are split off and turned outward around the shoulder, nothing is stretched."""
import bpy, bmesh, sys, math, re
from mathutils import Matrix, Vector
args = sys.argv[sys.argv.index("--") + 1:]
src, dst, deg, reach = args[:4]
mirror = args[4] if len(args) > 4 else None  # 'Left': the right arm becomes a mirror of the left one
deg, reach = float(deg), float(reach)
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
for o in [o for o in bpy.data.objects if o.type == 'MESH' and o.parent != arm]:
    bpy.data.objects.remove(o)
mesh = next(o for o in bpy.data.objects if o.type == 'MESH')
W = arm.matrix_world
def seg(p, a, b):
    ab = b - a
    f = max(0.0, min(1.0, (p - a).dot(ab) / max(ab.length_squared, 1e-12)))
    return (p - (a + ab * f)).length
bones = arm.data.bones
lsh, rsh = W @ bones['mixamorig:LeftArm'].head_local, W @ bones['mixamorig:RightArm'].head_local
side_axis = (lsh - rsh).normalized()
fwd = side_axis.cross(Vector((0, 0, 1))).normalized()
bm = bmesh.new(); bm.from_mesh(mesh.data)
dl = bm.verts.layers.deform.verify()
gname = {g.index: g.name for g in mesh.vertex_groups}
moved = 0
good = None
for side, sign in (('Left', 1), ('Right', -1)):
    chain = [b for b in bones if re.match(rf'mixamorig:{side}(Arm|ForeArm|Hand)', b.name)]
    segs = [(W @ b.head_local, W @ b.tail_local) for b in chain]
    names = {b.name for b in chain}
    def is_arm(v):
        w = sum(x for g, x in v[dl].items() if gname[g] in names)
        p = mesh.matrix_world @ v.co
        return w > 0.5 and min(seg(p, a, b) for a, b in segs) < reach
    flag = {v: is_arm(v) for v in bm.verts}
    faces = [f for f in bm.faces if all(flag[v] for v in f.verts)]
    if mirror and side != mirror:
        hand = [(W @ b.head_local, W @ b.tail_local) for b in chain if 'Hand' in b.name]
        near = lambda v: min(seg(mesh.matrix_world @ v.co, a, b) for a, b in hand) < 0.035
        gone = set(faces) | {f for f in bm.faces if all(near(v) for v in f.verts)}
        bmesh.ops.delete(bm, geom=list(gone), context='FACES')
        mid = (lsh + rsh) / 2
        n = side_axis
        H = Matrix(((1-2*n.x*n.x, -2*n.x*n.y, -2*n.x*n.z, 0), (-2*n.x*n.y, 1-2*n.y*n.y, -2*n.y*n.z, 0), (-2*n.x*n.z, -2*n.y*n.z, 1-2*n.z*n.z, 0), (0, 0, 0, 1)))
        Mw = mesh.matrix_world.inverted() @ Matrix.Translation(mid) @ H @ Matrix.Translation(-mid) @ mesh.matrix_world
        dup = bmesh.ops.duplicate(bm, geom=good)
        nf = [g for g in dup['geom'] if isinstance(g, bmesh.types.BMFace)]
        for v in {v for f in nf for v in f.verts}:
            v.co = Mw @ v.co
        bmesh.ops.reverse_faces(bm, faces=nf)
        continue
    out = bmesh.ops.split(bm, geom=faces)
    verts = {v for f in out['geom'] if isinstance(f, bmesh.types.BMFace) for v in f.verts}
    pivot = lsh if side == 'Left' else rsh
    R = Matrix.Translation(pivot) @ Matrix.Rotation(math.radians(sign * deg), 4, fwd) @ Matrix.Translation(-pivot)
    M = mesh.matrix_world.inverted() @ R @ mesh.matrix_world
    # scraps that came off with the arm (a strip of skirt, a holster) are dropped
    # (welded by position: the mesh is cut along its UV seams)
    parent = {}
    def find(x):
        while parent.setdefault(x, x) != x:
            parent[x] = parent[parent[x]]; x = parent[x]
        return x
    key = lambda v: (round(v.co.x, 4), round(v.co.y, 4), round(v.co.z, 4))
    for v in verts:
        for e in v.link_edges:
            parent[find(key(v))] = find(key(e.other_vert(v)))
    groups = {}
    for v in verts:
        groups.setdefault(find(key(v)), []).append(v)
    big = max(len(g) for g in groups.values()) if groups else 0
    drop = [v for g in groups.values() if len(g) < 0.5 * big for v in g]
    keep = verts - set(drop)
    bmesh.ops.delete(bm, geom=drop, context='VERTS')
    for v in keep:
        v.co = M @ v.co
    moved += len(keep)
    good = [f for f in bm.faces if all(v in keep for v in f.verts)]
bm.to_mesh(mesh.data); bm.free()
for m in list(mesh.modifiers):
    mesh.modifiers.remove(m)
mesh.parent = None
bpy.data.objects.remove(arm)
print('POSE_A', moved)
bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB', export_animations=False, export_skins=False)
