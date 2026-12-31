#!/usr/bin/env python3
"""Prepara l'auto del gioco (`assets/veicoli/rav4.glb`) dal modello di S-Garage.

    pip install bpy pillow
    scripts/auto.py MODELLO.glb USCITA.glb [--guarda CARTELLA]

Il modello è «Toyota RAV4 5door 2000» di Nieve5677 (Sketchfab, CC BY 4.0). Qui
si cambia: metri al posto dei centimetri, origine a terra a metà fra gli assi,
ruote staccate, un terzo dei triangoli, vetri trasparenti, fanali che si
accendono, targa nostra, niente stemmi. Se il file è compresso con meshopt va
prima aperto (gltf-transform), perché Blender come libreria non lo legge.

Il gioco cerca questi nodi: `CORPO`, `RUOTA_1`…`RUOTA_4` (davanti a sinistra, a
destra, dietro a sinistra, a destra), con l'origine nel mozzo; e questi
materiali: `VERNICE`, `FARI`, `STOP`.
"""
import math
import sys
import tempfile
from pathlib import Path

import bpy
from mathutils import Matrix, Vector
from PIL import Image, ImageDraw, ImageFont

FONT = Path(__file__).resolve().parent.parent / "assets/fonts/BarlowCondensed-SemiBold.ttf"
#: Dove sta ogni assale nel file (avanti, in centimetri).
FRONT, REAR = 129.94, -113.99
#: Triangoli che restano, per materiale.
KEEP = {"sgarage_vernice": 0.3, "sgarage_vetri": 0.35, "clearglass": 0.3, "chrome": 0.6, "tire": 0.55, "material": 0.7, "black": 0.65}


def name_of(thing):
    return thing.data.materials[0].name if thing.data.materials else ""


def box_of(thing):
    points = [thing.matrix_world @ Vector(corner) for corner in thing.bound_box]
    return [Vector(f(p[i] for p in points) for i in range(3)) for f in (min, max)]


def only(*things):
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]


def join(things, name):
    only(*things)
    if len(things) > 1:
        bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    whole.name = whole.data.name = name
    return whole


def lighter(thing, part):
    only(thing)
    # I vertici doppi terrebbero aperte le cuciture.
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.remove_doubles(threshold=0.01)
    bpy.ops.object.mode_set(mode="OBJECT")
    if thing.data.has_custom_normals:
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    mod = thing.modifiers.new("meno", "DECIMATE")
    mod.ratio = part
    mod.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier="meno")
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(32))


def plate(folder):
    """Una targa inventata: Ariminum fu fondata nel 268 avanti Cristo."""
    sheet = Image.new("RGB", (1040, 220), (232, 232, 228))
    draw = ImageDraw.Draw(sheet)
    for x in (0, 950):
        draw.rectangle((x, 0, x + 90, 220), fill=(18, 60, 150))
    draw.text((45, 170), "I", font=ImageFont.truetype(str(FONT), 60), fill="white", anchor="mm")
    draw.text((520, 112), "AR 268 NM", font=ImageFont.truetype(str(FONT), 210), fill=(20, 20, 22), anchor="mm")
    path = Path(folder) / "targa.png"
    sheet.save(path)
    return bpy.data.images.load(str(path))


def shade(mat, **values):
    shader = next(node for node in mat.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    for key, value in values.items():
        shader.inputs[key.replace("_", " ")].default_value = value
    return shader


def lamp(at, size, mat):
    """Una lampadina schiacciata, dietro il vetro del faro."""
    bpy.ops.mesh.primitive_uv_sphere_add(segments=16, ring_count=8, location=at)
    thing = bpy.context.view_layer.objects.active
    thing.scale = size
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.object.shade_smooth()
    thing.data.materials.append(mat)
    return thing


def main():
    source, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    work = tempfile.mkdtemp()
    things = []
    for thing in list(bpy.data.objects):
        low, high = box_of(thing) if thing.type == "MESH" else (Vector(), Vector())
        small = (high - low).length < 13
        emblem = thing.type == "MESH" and name_of(thing) == "chrome" and small
        bare = any(word in thing.name for word in ("scoperta", "supporto", "fondo"))
        if thing.type != "MESH" or emblem or bare:
            bpy.data.objects.remove(thing)
            continue
        things.append(thing)
    for thing in things:
        world = thing.matrix_world.copy()
        thing.parent = None
        thing.data = thing.data.copy()
        thing.data.transform(world)
        thing.matrix_world = Matrix.Identity(4)

    # Le luci hanno un materiale loro.
    materials = bpy.data.materials
    stop = materials["redglass"].copy()
    stop.name = "STOP"
    for thing in things:
        if name_of(thing) == "redglass":
            thing.data.materials[0] = stop
    bulbs = materials.new("FARI")
    bulbs.use_nodes = True
    shade(bulbs, Base_Color=(0.9, 0.9, 0.86, 1), Roughness=0.15)
    things += [lamp((x, 175.5, 85.0), (5.2, 2.0, 4.4), bulbs) for x in (-56, 56)]

    for thing in things:
        part = KEEP.get(name_of(thing), 1.0)
        if part < 1.0 and len(thing.data.polygons) > 1500:
            lighter(thing, part)

    # Dischi: quattro in un pezzo solo.
    discs = next(thing for thing in things if name_of(thing) == "brakedisk")
    things.remove(discs)
    only(discs)
    bpy.ops.mesh.separate(type="LOOSE")
    things += list(bpy.context.selected_objects)

    wheels = [[], [], [], []]
    body = []
    for thing in things:
        low, high = box_of(thing)
        middle = (low + high) / 2
        turning = name_of(thing) in ("tire", "material", "brakedisk") and (high - low).x < 40 and middle.z < 45
        if not turning:
            body.append(thing)
            continue
        wheels[(0 if middle.y > 0 else 2) + (0 if middle.x < 0 else 1)].append(thing)

    vernice = materials["sgarage_vernice"]
    vernice.name = "VERNICE"
    shade(vernice, Roughness=0.3, Metallic=0.65)
    glass = materials["sgarage_vetri"]
    glass.name = "VETRI"
    shade(glass, Base_Color=(0.012, 0.016, 0.018, 1), Roughness=0.06, Metallic=0.0, Alpha=0.42)
    glass.surface_render_method = "BLENDED"
    board = materials["sgarage_targa"]
    board.name = "TARGA"
    picture = board.node_tree.nodes.new("ShaderNodeTexImage")
    picture.image = plate(work)
    board.node_tree.links.new(picture.outputs[0], shade(board).inputs["Base Color"])

    # Metri; a terra, a metà fra gli assi.
    small = Matrix.Scale(0.01, 4) @ Matrix.Translation((0, -(FRONT + REAR) / 2, 0))
    whole = join(body, "CORPO")
    whole.data.transform(small)
    for at, parts in enumerate(wheels):
        wheel = join(parts, f"RUOTA_{at + 1}")
        wheel.data.transform(small)
        low, high = box_of(wheel)
        hub = Vector(((0.7406 if at % 2 else -0.7406), (1.2197 if at < 2 else -1.2197), 0.3307))
        wheel.data.transform(Matrix.Translation(-hub))
        wheel.location = hub
    count = 0
    for thing in bpy.data.objects:
        thing.data.validate()
        thing.data.calc_loop_triangles()
        count += len(thing.data.loop_triangles)
        low, high = box_of(thing)
        print(thing.name, len(thing.data.loop_triangles), [round(v, 3) for v in (*low, *high)], [m.name for m in thing.data.materials], flush=True)
    print("triangoli:", count, flush=True)
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=str(out), export_format="GLB", export_yup=True, export_animations=False,
                              export_copyright="Toyota RAV4 5door 2000 di Nieve5677, CC BY 4.0, modificato")
    if "--guarda" in sys.argv:
        look(Path(sys.argv[sys.argv.index("--guarda") + 1]))


def look(folder):
    folder.mkdir(parents=True, exist_ok=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = 24, True
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.56, 0.66, 1)
    scene.world = world
    sun = bpy.data.objects.new("s", bpy.data.lights.new("s", "SUN"))
    sun.data.energy, sun.rotation_euler = 3, (0.6, 0.3, 0.5)
    scene.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=40)
    camera = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    camera.data.clip_start = 0.02
    scene.collection.objects.link(camera)
    scene.camera = camera
    views = [((-3.6, 4.6, 1.5), (0, 0.2, 0.75), 38), ((3.4, -4.9, 1.7), (0, -0.2, 0.8), 38), ((-0.36, -0.12, 1.24), (-0.3, 3, 1.05), 20)]
    for at, (eye, target, lens) in enumerate(views):
        camera.location, camera.data.lens = eye, lens
        camera.rotation_euler = (Vector(target) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(folder / f"auto-{at}.png")
        bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()
