"""The reference character: a Synty soldier with Mixamo clips retargeted onto its rig, written as one glTF.

Run headless (docs/how-to/make-a-character.md):

    blender -b --factory-startup -P tools/blender/character.py -- \
        --synty ~/workplace/synty --clips /home2/quiet-research/sources/mixamo --out assets/characters

Writes `soldier.glb` (mesh, skeleton, texture, one animation a clip) and `soldier.ron` (each clip's kind, length and
the ground speed its hips travelled at; the clip itself plays in place). The glTF faces +Z, glTF's front.

Retargeting: both skeletons rest in a T-pose, so each Mixamo bone's world-space rotation away from its rest is
given to the matching Synty bone, from its own rest. Bones Mixamo lacks (fingers, eyes, the root) stay at rest.
"""

import argparse
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


CHARACTER = "POLYGON_BattleRoyale_Source_Files_v5/FBX/Characters/SK_Chr_MilitaryMale_01.fbx"
TEXTURE = "POLYGON_BattleRoyale_Source_Files_v5/Textures/PolygonBattleRoyale_Texture_01_A.png"
# The rifle slung on the soldier's back, and its atlas's name.
RIFLE = "POLYGON_BattleRoyale_Source_Files_v5/FBX/SM_Wep_Rifle_Assault_01.fbx"
RIFLE_ATLAS = "Wep_Skin_01"

# Quiet's name for each captured clip, its kind (`idle`, `cycle`: a loop the feet travel by, `once`) and its
# Mixamo file. The game poses the driven soldier itself (ADR 0011); these play in the lineup.
CLIPS = [
    ("idle", "idle", "man-idle.fbx"),
    ("jog_forward", "cycle", "Jog Forward.fbx"),
    ("jog_backward", "cycle", "Jog Backward.fbx"),
    ("jog_strafe_left", "cycle", "Jog Strafe Left.fbx"),
    ("jog_strafe_right", "cycle", "Jog Strafe Right.fbx"),
    ("jog_diagonal_forward_1", "cycle", "Jog Forward Diagonal.fbx"),
    ("jog_diagonal_forward_2", "cycle", "Jog Forward Diagonal(1).fbx"),
    ("jog_diagonal_backward_1", "cycle", "Jog Backward Diagonal.fbx"),
    ("jog_diagonal_backward_2", "cycle", "Jog Backward Diagonal(1).fbx"),
    ("jump_up", "once", "Jumping Up.fbx"),
    ("fall_to_landing", "once", "Falling To Landing.fbx"),
    ("death_from_front", "once", "man-death-from-front.fbx"),
]

# Mixamo's bone (without its `mixamorig:` prefix) -> Synty's.
BONES = {
    "Hips": "Hips",
    "Spine": "Spine_01",
    "Spine1": "Spine_02",
    "Spine2": "Spine_03",
    "Neck": "Neck",
    "Head": "Head",
    "LeftShoulder": "Clavicle_L",
    "LeftArm": "Shoulder_L",
    "LeftForeArm": "Elbow_L",
    "LeftHand": "Hand_L",
    "RightShoulder": "Clavicle_R",
    "RightArm": "Shoulder_R",
    "RightForeArm": "Elbow_R",
    "RightHand": "Hand_R",
    "LeftUpLeg": "UpperLeg_L",
    "LeftLeg": "LowerLeg_L",
    "LeftFoot": "Ankle_L",
    "LeftToeBase": "Ball_L",
    "RightUpLeg": "UpperLeg_R",
    "RightLeg": "LowerLeg_R",
    "RightFoot": "Ankle_R",
    "RightToeBase": "Ball_R",
}

# Mixamo's clips are sampled at this rate and written at it.
FPS = 30


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--synty", type=Path, required=True, help="the folder of Synty packs")
    parser.add_argument("--clips", type=Path, required=True, help="the folder of Mixamo FBX clips")
    parser.add_argument("--out", type=Path, required=True, help="where soldier.glb and soldier.ron go")
    return parser.parse_args(argv)


def import_fbx(path):
    """Import an FBX; return its armature and every object it brought."""
    if not path.is_file():
        sys.exit(f"character.py: no such file: {path}")
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    armatures = [o for o in new if o.type == "ARMATURE"]
    if len(armatures) != 1:
        sys.exit(f"character.py: {path.name} holds {len(armatures)} armatures, not one")
    return armatures[0], new


def soldier(synty):
    """The Synty soldier in metres, its world the armature's space, its atlas on its material."""
    arm, objects = import_fbx(synty / CHARACTER)
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = arm
    # The FBX carries centimetres and an axis turn on its objects: put both into the bones and vertices.
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    if arm.animation_data:
        arm.animation_data_clear()
    image = bpy.data.images.load(str(synty / TEXTURE))
    for o in objects:
        if o.type != "MESH":
            continue
        for slot in o.material_slots:
            for node in slot.material.node_tree.nodes:
                if node.type == "TEX_IMAGE":
                    node.image = image
    for bone in arm.pose.bones:
        bone.rotation_mode = "QUATERNION"
    return arm


def sling(arm, synty):
    """A rifle across the back, muzzle up over the right shoulder, carried by the chest's bone."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=str(synty / RIFLE))
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    if not meshes:
        sys.exit(f"character.py: {RIFLE} holds no mesh")
    bpy.ops.object.select_all(action="DESELECT")
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    for o in new:
        if o.type != "MESH":
            bpy.data.objects.remove(o, do_unlink=True)
    if len(meshes) > 1:
        bpy.ops.object.join()
    rifle = bpy.context.view_layer.objects.active
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    rifle.name = rifle.data.name = "rifle"
    corners = [Vector(corner) for corner in rifle.bound_box]
    rifle.data.transform(Matrix.Translation(-sum(corners, Vector()) / 8))
    atlases = sorted(synty.rglob(RIFLE_ATLAS + ".png"))
    if not atlases:
        sys.exit(f"character.py: no {RIFLE_ATLAS}.png under {synty}")
    mat = bpy.data.materials.new("rifle")
    texture = mat.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = bpy.data.images.load(str(atlases[0]))
    texture.image.scale(1024, 1024)
    texture.image.pack()
    mat.node_tree.links.new(texture.outputs["Color"], mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
    rifle.data.materials.clear()
    rifle.data.materials.append(mat)
    # Its longest side lies up the back, leaning to the right shoulder; its thinnest is the gap to the back.
    size = list(rifle.dimensions)
    long, thin = size.index(max(size)), size.index(min(size))
    other = 3 - long - thin
    axes = [None, None, None]
    axes[long] = Vector((-0.42, 0.0, 0.9)).normalized()
    axes[thin] = Vector((0.0, 1.0, 0.0))
    even = (long, thin, other) in ((0, 1, 2), (1, 2, 0), (2, 0, 1))
    axes[other] = axes[long].cross(axes[thin]) if even else axes[thin].cross(axes[long])
    turn = Matrix((axes[0], axes[1], axes[2])).transposed().to_4x4()
    chest = arm.data.bones["Spine_03"].head_local
    rifle.parent, rifle.parent_type, rifle.parent_bone = arm, "BONE", "Spine_03"
    bpy.context.view_layer.update()
    rifle.matrix_world = Matrix.Translation((chest.x - 0.05, chest.y + 0.17, chest.z - 0.2)) @ turn
    print(f"character.py: rifle {max(size):.2f} m long slung on Spine_03")


def ordered(bones):
    """Bones, every parent before its children."""
    out = []

    def walk(bone):
        out.append(bone)
        for child in bone.children:
            walk(child)

    for bone in bones:
        if bone.parent is None:
            walk(bone)
    return out


def sample(src, target_rest):
    """Each frame of the source's clip: every mapped target bone's world rotation, and the hips' place."""
    action = src.animation_data.action
    first, last = (round(f) for f in action.frame_range)
    world = src.matrix_world
    rest = {b.name: (world @ b.matrix_local).to_quaternion() for b in src.data.bones}
    frames = []
    for frame in range(first, last + 1):
        bpy.context.scene.frame_set(frame)
        rotations = {}
        for mixamo, synty in BONES.items():
            bone = src.pose.bones["mixamorig:" + mixamo]
            posed = (world @ bone.matrix).to_quaternion()
            rotations[synty] = posed @ rest[bone.name].inverted() @ target_rest[synty]
        hips = world @ src.pose.bones["mixamorig:Hips"].head
        frames.append((rotations, hips))
    return frames


def write(tgt, name, frames, hips_scale):
    """Key the frames onto a new action of the target; return the clip's seconds and ground velocity."""
    seconds = (len(frames) - 1) / FPS
    start = frames[0][1]
    drift = frames[-1][1] - start
    drift.z = 0.0
    # A clip that travels plays in place: its drift is taken out frame by frame, and kept as its velocity.
    velocity = drift * hips_scale / seconds if seconds > 0 else Vector()
    action = bpy.data.actions.new(name)
    tgt.animation_data_create()
    tgt.animation_data.action = action
    rest_hips = tgt.data.bones["Hips"].head_local
    previous = {}
    for index, (rotations, hips) in enumerate(frames):
        offset = (hips - start - drift * (index / max(len(frames) - 1, 1))) * hips_scale
        hips_at = Vector((rest_hips.x + offset.x, rest_hips.y + offset.y, hips.z * hips_scale))
        posed = {}
        for bone in ordered(tgt.data.bones):
            if bone.parent:
                parent = posed[bone.parent.name] @ bone.parent.matrix_local.inverted() @ bone.matrix_local
            else:
                parent = bone.matrix_local.copy()
            if bone.name not in rotations:
                posed[bone.name] = parent
                continue
            head = hips_at if bone.name == "Hips" else parent.translation
            desired = Matrix.LocRotScale(head, rotations[bone.name], None)
            posed[bone.name] = desired
            basis = parent.inverted() @ desired
            pose = tgt.pose.bones[bone.name]
            rotation = basis.to_quaternion()
            if bone.name in previous and previous[bone.name].dot(rotation) < 0:
                rotation.negate()
            previous[bone.name] = rotation
            pose.rotation_quaternion = rotation
            pose.keyframe_insert("rotation_quaternion", frame=index)
            if bone.name == "Hips":
                pose.location = basis.translation
                pose.keyframe_insert("location", frame=index)
    tgt.animation_data.action = None
    action.use_fake_user = True
    # glTF is Y up with -Y of Blender's as +Z: a velocity on the ground in the file's space is (x, -y).
    return seconds, (velocity.x, -velocity.y)


def retarget(tgt, clips_dir):
    target_rest = {b.name: b.matrix_local.to_quaternion() for b in tgt.data.bones}
    tgt_hips = tgt.data.bones["Hips"].head_local.z
    rows = []
    for name, kind, file in CLIPS:
        src, objects = import_fbx(clips_dir / file)
        if bpy.context.scene.render.fps != FPS:
            sys.exit(f"character.py: {file} is at {bpy.context.scene.render.fps} fps, not {FPS}")
        src_hips = (src.matrix_world @ src.data.bones["mixamorig:Hips"].head_local).z
        frames = sample(src, target_rest)
        seconds, velocity = write(tgt, name, frames, tgt_hips / src_hips)
        rows.append((name, kind, seconds, velocity))
        source_action = src.animation_data.action
        for o in objects:
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.actions.remove(source_action)
        print(f"character.py: {name}: {seconds:.2f} s, {len(frames)} frames, ground velocity "
              f"({velocity[0]:.2f}, {velocity[1]:.2f}) m/s")
    return rows


def export(tgt, rows, out):
    out.mkdir(parents=True, exist_ok=True)
    bpy.context.scene.render.fps = FPS
    bpy.ops.object.select_all(action="DESELECT")
    tgt.select_set(True)
    for child in tgt.children:
        child.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(out / "soldier.glb"),
        export_format="GLB",
        use_selection=True,
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_yup=True,
    )
    lines = ["// Written by tools/blender/character.py: each clip's kind, seconds and ground velocity (x, z) in m/s,",
             "// in the glTF's space, which faces +Z. The clips play in place.", "(", "    clips: ["]
    for name, kind, seconds, (x, z) in rows:
        lines.append(f'        (name: "{name}", kind: {kind.capitalize()}, seconds: {seconds:.4f}, '
                     f'velocity: ({x:.4f}, {z:.4f})),')
    lines += ["    ],", ")", ""]
    (out / "soldier.ron").write_text("\n".join(lines), encoding="utf-8")


def main():
    args = parse_args()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    tgt = soldier(args.synty.expanduser())
    sling(tgt, args.synty.expanduser())
    rows = retarget(tgt, args.clips.expanduser())
    export(tgt, rows, args.out)
    print(f"character.py: wrote {args.out / 'soldier.glb'} and soldier.ron, {len(rows)} clips")


main()
