"""The outpost's props: Synty static meshes, in metres, each one named mesh at its own origin, in one glTF.

Run headless (docs/how-to/make-a-character.md#props):

    blender -b --factory-startup -P tools/blender/props.py -- --synty ~/workplace/synty --out assets/props

Writes `outpost.glb`. Each prop's file and atlas are found by its Synty name in the packs' `CATALOG.tsv`; atlases
are flat swatches, so they are embedded at 1024 px. Plants are multiplied by a dry tint, written as the material's
base colour factor.
"""

import argparse
import csv
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

# Quiet's name, the pack (a part of its folder's name), Synty's name, a scale (War's files are in centimetres
# twice over), and whether it is a plant.
PROPS = [
    ("guard_tower", "BattleRoyale", "SM_Prop_GuardTower_01", 1, False),
    ("radio_tower", "BattleRoyale", "SM_Prop_RadioTower_01", 1, False),
    ("small_building", "BattleRoyale", "SM_Bld_SmallBuilding_01", 1, False),
    ("shack", "BattleRoyale", "SM_Bld_WoodenShack_01", 1, False),
    ("tent", "BattleRoyale", "SM_Bld_Tent_02", 1, False),
    ("container", "BattleRoyale", "SM_Prop_Container_01", 1, False),
    ("truck", "BattleRoyale", "SM_Veh_Truck_01", 1, False),
    ("spotlight", "BattleRoyale", "SM_Prop_Spotlight_01", 1, False),
    ("barrier", "BattleRoyale", "SM_Prop_Barrier_04", 1, False),
    ("crate", "BattleRoyale", "SM_Prop_Crate_Large_01", 1, False),
    ("crate_long", "BattleRoyale", "SM_Prop_Crate_01", 1, False),
    ("barrel", "BattleRoyale", "SM_Prop_Barrel_01", 1, False),
    ("sandbag_wall", "War_Source", "SM_Env_Sandbag_Wall_02", 100, False),
    ("sandbag_curved", "War_Source", "SM_Env_Sandbag_Wall_Curved_01", 100, False),
    ("bush", "Generic", "SM_Gen_Env_Bush_02", 1, True),
    ("tree", "Generic", "SM_Gen_Env_Tree_03", 1, True),
    ("tree_dead", "Generic", "SM_Gen_Env_Tree_Dead_02", 1, False),
    ("rock", "Generic", "SM_Gen_Env_Rock_01", 1, False),
    ("rock_tall", "Generic", "SM_Gen_Env_Rock_08", 1, False),
    ("pebbles", "Generic", "SM_Gen_Env_Rock_Pebbles_02", 1, False),
    ("cloud_1", "BattleRoyale", "SM_Generic_Cloud_01", 1, False),
    ("cloud_2", "BattleRoyale", "SM_Generic_Cloud_02", 1, False),
    ("cloud_3", "BattleRoyale", "SM_Generic_Cloud_03", 1, False),
]

# What a plant's atlas colour is multiplied by: late-summer straw over Synty's green.
DRY = (1.0, 0.82, 0.42, 1.0)
ATLAS_SIZE = 1024


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--synty", type=Path, required=True, help="the folder of Synty packs")
    parser.add_argument("--out", type=Path, required=True, help="where outpost.glb goes")
    return parser.parse_args(argv)


def catalog(synty):
    """(pack folder, Synty name) -> (the FBX's path, its first atlas's name)."""
    rows = {}
    with open(synty / "CATALOG.tsv", newline="", encoding="utf-8") as file:
        for row in csv.reader(file, delimiter="\t"):
            if len(row) >= 8 and not row[0].startswith("#"):
                rows[(row[0], row[1])] = (synty / row[2], row[7].split(",")[0].strip())
    return rows


def find(rows, pack, name):
    found = [value for (folder, synty_name), value in rows.items() if synty_name == name and pack in folder]
    if len(found) != 1:
        sys.exit(f"props.py: {name} in a pack named *{pack}*: {len(found)} rows in CATALOG.tsv, not one")
    return found[0]


def material(synty, atlas, dry, made):
    """One material an atlas and tint: the atlas, multiplied by the dry tint for plants."""
    key = (atlas, dry)
    if key in made:
        return made[key]
    files = sorted(synty.rglob(atlas + ".png"))
    if not files:
        sys.exit(f"props.py: no {atlas}.png under {synty}")
    image = bpy.data.images.load(str(files[0]))
    image.scale(ATLAS_SIZE, ATLAS_SIZE)
    image.pack()
    mat = bpy.data.materials.new(atlas + ("_dry" if dry else ""))
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.85
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image
    if dry:
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        links.new(texture.outputs["Color"], mix.inputs["A"])
        mix.inputs["B"].default_value = DRY
        links.new(mix.outputs["Result"], shader.inputs["Base Color"])
    else:
        links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    made[key] = mat
    return mat


def prop(name, path, scale, mat):
    """Import one FBX as one mesh object named `name`, in metres, its transforms in its vertices."""
    if not path.is_file():
        sys.exit(f"props.py: no such file: {path}")
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    meshes = [o for o in new if o.type == "MESH"]
    if not meshes:
        sys.exit(f"props.py: {path.name} holds no mesh")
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
    obj = bpy.context.view_layer.objects.active
    obj.scale = [s * scale for s in obj.scale]
    obj.location = [v * scale for v in obj.location]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    # Synty's pivots are wherever its artists left them: every prop stands on its origin, centred over it, so a
    # prop scaled or turned stays where it was put.
    corners = [Vector(corner) for corner in obj.bound_box]
    low = min(c.z for c in corners)
    middle = sum(corners, Vector()) / 8
    obj.data.transform(Matrix.Translation((-middle.x, -middle.y, -low)))
    obj.name = obj.data.name = name
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    size = obj.dimensions
    print(f"props.py: {name}: {size.x:.2f} x {size.y:.2f} x {size.z:.2f} m, {len(obj.data.polygons)} faces")
    return obj


def main():
    args = parse_args()
    synty = args.synty.expanduser()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    rows, made = catalog(synty), {}
    for name, pack, synty_name, scale, dry in PROPS:
        path, atlas = find(rows, pack, synty_name)
        prop(name, path, scale, material(synty, atlas, dry, made))
    args.out.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(args.out / "outpost.glb"), export_format="GLB", export_yup=True)
    print(f"props.py: wrote {args.out / 'outpost.glb'}, {len(PROPS)} props")


main()
