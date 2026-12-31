#!/usr/bin/env python3
"""Fa `assets/personaggi/combattente.glb` dalla Universal Animation Library di
Quaternius (CC0): il manichino, le sole animazioni che servono, e le pose con
il fucile, che là non ci sono, calcolate piegando le braccia fino all'arma.

    scripts/personaggio.py CARTELLA_glTF USCITA.glb [--guarda anteprima.png]

Le animazioni escono divise in due: `gambe_*` muove bacino e gambe, `braccia_*`
dal petto in su. Così il gioco le mescola senza maschere. Due nodi vuoti
dicono al gioco dove sta l'arma (`ARMA`, nella mano destra) e com'è girato il
petto quando si mira diritto (`PETTO`, e `PETTO_PISTOLA`).
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

TYPES = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}

# --- quaternioni (x, y, z, w) -------------------------------------------------


def mul(a, b):
    x1, y1, z1, w1 = np.moveaxis(np.asarray(a, float), -1, 0)
    x2, y2, z2, w2 = np.moveaxis(np.asarray(b, float), -1, 0)
    return np.stack([
        w1 * x2 + x1 * w2 + y1 * z2 - z1 * y2,
        w1 * y2 - x1 * z2 + y1 * w2 + z1 * x2,
        w1 * z2 + x1 * y2 - y1 * x2 + z1 * w2,
        w1 * w2 - x1 * x2 - y1 * y2 - z1 * z2,
    ], -1)


def inv(q):
    return np.asarray(q, float) * [-1, -1, -1, 1]


def turn(q, v):
    v = np.asarray(v, float)
    t = 2 * np.cross(q[:3], v)
    return v + q[3] * t + np.cross(q[:3], t)


def about(axis, degrees):
    half = np.radians(degrees) / 2
    axis = np.asarray(axis, float)
    return np.append(axis / np.linalg.norm(axis) * np.sin(half), np.cos(half))


def between(a, b):
    """La rotazione più corta da una direzione a un'altra."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    q = np.append(np.cross(a, b), 1 + a @ b)
    return q / np.linalg.norm(q)


def mix(a, b, t):
    b = b if np.dot(a, b) >= 0 else -b
    q = a + (b - a) * t
    return q / np.linalg.norm(q)


# --- lettura --------------------------------------------------------------------


class Source:
    def __init__(self, folder):
        path = next(Path(folder).glob("*.gltf"))
        self.doc = json.loads(path.read_text())
        self.data = path.with_suffix(".bin").read_bytes()
        self.names = [node.get("name", "") for node in self.doc["nodes"]]
        self.parent = {}
        for index, node in enumerate(self.doc["nodes"]):
            for child in node.get("children", []):
                self.parent[child] = index
        self.clips = {clip["name"]: clip for clip in self.doc["animations"]}
        self.rest = {
            name: (np.array(node.get("translation", [0, 0, 0]), float), np.array(node.get("rotation", [0, 0, 0, 1]), float))
            for name, node in zip(self.names, self.doc["nodes"])
        }

    def read(self, index):
        accessor = self.doc["accessors"][index]
        view = self.doc["bufferViews"][accessor["bufferView"]]
        width, kind = WIDTH[accessor["type"]], TYPES[accessor["componentType"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        values = np.frombuffer(self.data, kind, count=width * accessor["count"], offset=start)
        return values.reshape(accessor["count"], width) if width > 1 else values

    def pose(self, clip, time):
        """Posizione e rotazione di ogni osso, rispetto al suo genitore."""
        pose = {name: [value.copy() for value in trs] for name, trs in self.rest.items()}
        clip = self.clips[clip]
        for channel in clip["channels"]:
            which = {"translation": 0, "rotation": 1}.get(channel["target"]["path"])
            if which is None:
                continue
            sampler = clip["samplers"][channel["sampler"]]
            times, values = self.read(sampler["input"]), self.read(sampler["output"]).astype(float)
            at = int(np.clip(np.searchsorted(times, time, "right") - 1, 0, len(times) - 1))
            after = min(at + 1, len(times) - 1)
            gap = times[after] - times[at]
            part = 0.0 if gap <= 0 else float(np.clip((time - times[at]) / gap, 0, 1))
            if which == 1:
                value = mix(values[at], values[after], part)
            else:
                value = values[at] + (values[after] - values[at]) * part
            pose[self.names[channel["target"]["node"]]][which] = value
        return pose

    def length(self, clip):
        clip = self.clips[clip]
        return max(float(self.read(sampler["input"])[-1]) for sampler in clip["samplers"])

    def world(self, pose):
        """Posizione e rotazione di ogni osso nello spazio del modello."""
        done = {}

        def visit(index):
            name = self.names[index]
            if name in done:
                return done[name]
            place, rotation = pose[name]
            if index in self.parent:
                above_place, above_rotation = visit(self.parent[index])
                place = above_place + turn(above_rotation, place)
                rotation = mul(above_rotation, rotation)
            done[name] = (place, rotation)
            return done[name]

        for index in range(len(self.names)):
            visit(index)
        return done


# --- le braccia fino all'arma ------------------------------------------------

UPPER = ("DEF-spine.002", "DEF-spine.003", "DEF-neck", "DEF-head", "DEF-shoulder", "DEF-upper_arm", "DEF-forearm",
         "DEF-hand", "DEF-f_", "DEF-thumb")


def is_upper(name):
    return name.startswith(UPPER)


def set_world(source, pose, name, rotation):
    """Gira un osso perché nello spazio del modello stia così."""
    above = source.names[source.parent[source.names.index(name)]]
    pose[name][1] = mul(inv(source.world(pose)[above][1]), rotation)


def reach(source, pose, side, wrist, hand, elbow_towards):
    """Piega un braccio perché il polso arrivi in un punto, la mano così."""
    upper, fore, palm = (f"DEF-{part}.{side}" for part in ("upper_arm", "forearm", "hand"))
    world = source.world(pose)
    shoulder, elbow, hold = world[upper][0], world[fore][0], world[palm][0]
    long, short = np.linalg.norm(elbow - shoulder), np.linalg.norm(hold - elbow)
    gap = wrist - shoulder
    far = min(np.linalg.norm(gap), (long + short) * 0.999)
    ahead = gap / np.linalg.norm(gap)
    along = (long**2 - short**2 + far**2) / (2 * far)
    aside = np.sqrt(max(long**2 - along**2, 0))
    out = elbow_towards - ahead * (elbow_towards @ ahead)
    out /= np.linalg.norm(out)
    joint = shoulder + ahead * along + out * aside
    set_world(source, pose, upper, mul(between(elbow - shoulder, joint - shoulder), world[upper][1]))
    world = source.world(pose)
    set_world(source, pose, fore, mul(between(world[palm][0] - world[fore][0], shoulder + ahead * far - world[fore][0]), world[fore][1]))
    set_world(source, pose, palm, hand)


# Il modello guarda verso +Z; l'arma, nelle sue misure, verso −Z.
ABOUT_FACE = about([0, 1, 0], 180)
# Dov'è l'impugnatura e dove la mano sinistra, nelle misure dell'arma.
GRIP = np.array([0.0, -0.070, 0.075])
GUARD = np.array([0.0, 0.004, -0.235])
MAGAZINE = np.array([0.0, -0.12, -0.085])


def hold(source, gun_at, gun_turn, chest, left=GUARD, head=0.0):
    """Il busto con l'arma in mano: `gun_at` e `gun_turn` nello spazio del
    modello, `chest` di quanto il petto è girato (gradi)."""
    pose = source.pose("Pistol_Aim_Neutral", 0.0)
    for name, trs in source.pose("Idle_Loop", 0.0).items():
        if not is_upper(name) or name.startswith(("DEF-spine", "DEF-neck", "DEF-head")):
            pose[name] = trs
    before = source.world(source.pose("Pistol_Aim_Neutral", 0.0))
    straight = source.world(pose)
    body = about([0, 1, 0], -chest)
    set_world(source, pose, "DEF-spine.002", mul(body, straight["DEF-spine.002"][1]))
    # La testa guarda avanti, china sul mirino.
    look = mul(about([0, 0, 1], head), about([1, 0, 0], abs(head) * 0.9))
    set_world(source, pose, "DEF-neck", mul(mix(np.array([0, 0, 0, 1.0]), look, 0.5), straight["DEF-neck"][1]))
    set_world(source, pose, "DEF-head", mul(look, straight["DEF-head"][1]))
    turned = mul(gun_turn, ABOUT_FACE)
    place = lambda point: gun_at + turn(turned, point)
    # Le mani stanno all'arma come stavano alla pistola, che guardava avanti.
    right = mul(gun_turn, before["DEF-hand.R"][1])
    palm = lambda hand, side: turn(hand, [-0.012 * side, 0.085, 0.030])
    reach(source, pose, "R", place(GRIP) - palm(right, -1), right, np.array([-0.75, -0.8, -0.15]))
    # La sinistra tiene da sotto.
    left_hand = mul(mul(gun_turn, about([0, 0, 1], -38)), before["DEF-hand.L"][1])
    reach(source, pose, "L", place(left) - palm(left_hand, 1), left_hand, np.array([0.55, -1.0, -0.1]))
    return pose, (gun_at, turned)


def poses(source):
    """Le pose con il fucile, per nome: a ciascuna i suoi momenti."""
    flat = np.array([0, 0, 0, 1.0])
    at = np.array([-0.105, 1.445, 0.345])
    aim, gun = hold(source, at, flat, 34, head=-9)
    lift = lambda up: hold(source, at + [0, up, 0], flat, 34, head=-9)[0]
    low_turn = mul(about([0, 1, 0], 38), about([1, 0, 0], 34))
    low, _ = hold(source, np.array([-0.10, 1.27, 0.30]), low_turn, 14)
    tilt = mul(about([0, 0, 1], 24), about([1, 0, 0], -12))
    near = np.array([-0.10, 1.40, 0.33])
    out, _ = hold(source, near, tilt, 30, left=MAGAZINE)
    away, _ = hold(source, near, tilt, 30, left=np.array([0.10, -0.44, 0.16]))
    # La pistola: la posa che c'era già, sulle gambe ferme.
    pistol = source.pose("Pistol_Aim_Neutral", 0.0)
    return {
        "pistola": [(0.0, pistol), (1.0, pistol)],
        "mira": [(0.0, aim), (1.1, lift(0.006)), (2.4, aim)],
        "corsa": [(0.0, low), (1.0, low)],
        "ricarica": [(0.0, aim), (0.35, out), (0.75, away), (1.15, away), (1.5, out), (1.68, out), (2.1, aim)],
    }, gun


# --- scrittura -------------------------------------------------------------------


class Target:
    def __init__(self):
        self.data = bytearray()
        self.views, self.accessors = [], []

    def add(self, values, kind, bounds=False, target=None):
        values = np.ascontiguousarray(values)
        while len(self.data) % 4:
            self.data.append(0)
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": values.nbytes}
        if target:
            view["target"] = target
        self.views.append(view)
        code = next(code for code, of in TYPES.items() if of == values.dtype.type)
        accessor = {"bufferView": len(self.views) - 1, "componentType": code, "count": len(values), "type": kind}
        if bounds:
            flat = values.reshape(len(values), -1)
            accessor |= {"min": flat.min(0).tolist(), "max": flat.max(0).tolist()}
        self.accessors.append(accessor)
        self.data += values.tobytes()
        return len(self.accessors) - 1


def build(source, out):
    target = Target()
    primitives = []
    for part in source.doc["meshes"][0]["primitives"]:
        attributes = {}
        for name in ("POSITION", "NORMAL", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"):
            index = part["attributes"][name]
            kind = source.doc["accessors"][index]["type"]
            attributes[name] = target.add(source.read(index), kind, name == "POSITION", 34962)
        indices = target.add(source.read(part["indices"]), "SCALAR", target=34963)
        primitives.append({"attributes": attributes, "indices": indices, "material": part["material"]})
    skin = source.doc["skins"][0]
    matrices = target.add(source.read(skin["inverseBindMatrices"]), "MAT4")

    nodes = [dict(node) for node in source.doc["nodes"]]
    made, gun = poses(source)
    aim = made["mira"][0][1]
    world = source.world(aim)
    hand = world["DEF-hand.R"]
    back = inv(hand[1])
    nodes.append({"name": "ARMA", "translation": turn(back, gun[0] - hand[0]).tolist(), "rotation": mul(back, gun[1]).tolist()})
    index = source.names.index("DEF-hand.R")
    nodes[index]["children"] = nodes[index].get("children", []) + [len(nodes) - 1]
    nodes.append({"name": "PETTO", "rotation": world["DEF-spine.002"][1].tolist()})
    chest = source.world(made["pistola"][0][1])["DEF-spine.002"][1]
    nodes.append({"name": "PETTO_PISTOLA", "rotation": chest.tolist()})
    root = [node for node in source.doc["scenes"][0]["nodes"]] + [len(nodes) - 2, len(nodes) - 1]

    animations = []

    def clip(name, moments, bones):
        """Un'animazione dai suoi momenti; gli ossi fermi hanno un momento solo."""
        times = np.array([time for time, _ in moments], np.float32)
        both = target.add(times, "SCALAR", True)
        once = target.add(times[:1], "SCALAR", True)
        channels, samplers = [], []
        for index, bone in enumerate(source.names):
            if not bones(bone) or bone in ("Rig", "Mannequin", "root", ""):
                continue
            for which, path, kind in ((1, "rotation", "VEC4"), (0, "translation", "VEC3")):
                if which == 0 and bone != "DEF-hips":
                    continue
                values = np.array([pose[bone][which] for _, pose in moments])
                if which == 1:
                    for at in range(1, len(values)):
                        if values[at] @ values[at - 1] < 0:
                            values[at] = -values[at]
                still = np.abs(values - values[0]).max() < 2e-4
                values = (values[:1] if still else values).astype(np.float32)
                samplers.append({"input": once if still else both, "output": target.add(values, kind), "interpolation": "LINEAR"})
                channels.append({"sampler": len(samplers) - 1, "target": {"node": index, "path": path}})
        animations.append({"name": name, "channels": channels, "samplers": samplers})

    def sampled(name, rate=24):
        length = source.length(name)
        count = max(int(round(length * rate)), 1)
        return [(length * at / count, source.pose(name, length * at / count)) for at in range(count + 1)]

    lower = lambda bone: not is_upper(bone)
    for name, of in (("fermo", "Idle_Loop"), ("passo", "Walk_Loop"), ("corsetta", "Jog_Fwd_Loop"), ("corsa", "Sprint_Loop"),
                     ("chino", "Crouch_Idle_Loop"), ("chino_passo", "Crouch_Fwd_Loop"), ("salto", "Jump_Loop")):
        clip(f"gambe_{name}", sampled(of, 12 if "Idle" in of or "Jump" in of else 24), lower)
    for name, moments in made.items():
        clip(f"braccia_{name}", moments, is_upper)
    clip("morte", sampled("Death01"), lambda bone: True)

    document = {
        "asset": {"version": "2.0", "generator": "scripts/personaggio.py; Quaternius, Universal Animation Library (CC0)"},
        "scene": 0,
        "scenes": [{"nodes": root}],
        "nodes": nodes,
        "meshes": [{"name": "Combattente", "primitives": primitives}],
        "skins": [{"joints": skin["joints"], "inverseBindMatrices": matrices}],
        "materials": [{"name": material["name"]} for material in source.doc["materials"]],
        "animations": animations,
        "accessors": target.accessors,
        "bufferViews": target.views,
        "buffers": [{"byteLength": len(target.data)}],
    }
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    while len(target.data) % 4:
        target.data.append(0)
    total = 12 + 8 + len(text) + 8 + len(target.data)
    out.write_bytes(b"glTF" + struct.pack("<II", 2, total) + struct.pack("<I4s", len(text), b"JSON") + text
                    + struct.pack("<I4s", len(target.data), b"BIN\0") + bytes(target.data))
    print(f"{out}: {total / 1e6:.2f} MB, {len(animations)} animazioni")
    return made, gun


# --- anteprima ---------------------------------------------------------------------


def preview(source, made, gun, out):
    """Ogni posa da davanti, da destra e da sinistra, con un'arma di assi."""
    from PIL import Image

    skin = source.doc["skins"][0]
    matrices = source.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    solids = [((0, 0.034, -0.065), (0.042, 0.046, 0.27)), ((0, -0.07, 0.075), (0.03, 0.11, 0.045)), ((0, -0.01, 0.2), (0.03, 0.09, 0.16)),
              ((0, 0.03, -0.33), (0.055, 0.055, 0.25)), ((0, 0.03, -0.55), (0.02, 0.02, 0.2)), ((0, -0.12, -0.085), (0.03, 0.16, 0.06))]
    tiles = []
    for name, pose in [(name, moments[at][1]) for name, moments in made.items() for at in ((0,) if name != "ricarica" else (1, 2))]:
        world = source.world(pose)
        corners, faces, shades = [], [], []
        joints = []
        for number, joint in enumerate(skin["joints"]):
            place, q = world[source.names[joint]]
            matrix = np.eye(4)
            matrix[:3, :3] = np.stack([turn(q, axis) for axis in np.eye(3)], 1)
            matrix[:3, 3] = place
            joints.append(matrix @ matrices[number])
        joints = np.array(joints)
        first = 0
        for part in source.doc["meshes"][0]["primitives"]:
            points = source.read(part["attributes"]["POSITION"])
            which, weights = source.read(part["attributes"]["JOINTS_0"]), source.read(part["attributes"]["WEIGHTS_0"])
            four = np.concatenate([points, np.ones((len(points), 1))], 1)
            skinned = np.einsum("nk,nkij,nj->ni", weights, joints[which], four)[:, :3]
            index = source.read(part["indices"]).reshape(-1, 3).astype(int) + first
            corners.append(skinned), faces.append(index), shades.append(np.full(len(index), 0.8 if part["material"] == 0 else 0.5))
            first += len(points)
        hand = world["DEF-hand.R"]
        aim = source.world(made["mira"][0][1])["DEF-hand.R"]
        local = (turn(inv(aim[1]), gun[0] - aim[0]), mul(inv(aim[1]), gun[1]))
        at, q = hand[0] + turn(hand[1], local[0]), mul(hand[1], local[1])
        for centre, size in solids:
            box = np.array([[x, y, z] for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]) * np.array(size) / 2 + centre
            corners.append(np.array([at + turn(q, corner) for corner in box]))
            index = np.array([[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]])
            faces.append(index + first), shades.append(np.full(12, 0.25))
            first += 8
        corners, faces, shades = np.concatenate(corners), np.concatenate(faces), np.concatenate(shades)
        row = []
        for angle in (0, 90, -90, 200):
            q = about([0, 1, 0], angle)
            seen = np.array([turn(q, corner) for corner in corners])
            size, scale = (330, 520), 270
            flat = np.stack([size[0] / 2 + seen[:, 0] * scale, size[1] - 15 - seen[:, 1] * scale], 1)
            picture, depth = np.full((size[1], size[0]), 235, np.uint8), np.full((size[1], size[0]), -9.0)
            for face, shade in zip(faces, shades):
                a, b, c = flat[face]
                low, high = np.floor(np.min([a, b, c], 0)).astype(int), np.ceil(np.max([a, b, c], 0)).astype(int)
                low, high = np.maximum(low, 0), np.minimum(high, [size[0] - 1, size[1] - 1])
                area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
                if abs(area) < 1e-6 or (high < low).any():
                    continue
                normal = np.cross(seen[face[1]] - seen[face[0]], seen[face[2]] - seen[face[0]])
                light = abs(normal @ [0.35, 0.5, 0.8]) / (np.linalg.norm(normal) + 1e-9)
                y, x = np.mgrid[low[1]:high[1] + 1, low[0]:high[0] + 1]
                u = ((b[0] - x) * (c[1] - y) - (b[1] - y) * (c[0] - x)) / area
                v = ((c[0] - x) * (a[1] - y) - (c[1] - y) * (a[0] - x)) / area
                z = u * seen[face[0], 2] + v * seen[face[1], 2] + (1 - u - v) * seen[face[2], 2]
                inside = (u >= 0) & (v >= 0) & (u + v <= 1) & (z > depth[y, x])
                depth[y[inside], x[inside]] = z[inside]
                picture[y[inside], x[inside]] = int(255 * shade * (0.35 + 0.65 * light))
            row.append(picture)
        tiles.append(np.concatenate(row, 1))
    Image.fromarray(np.concatenate(tiles, 0)).save(out)


if __name__ == "__main__":
    library = Source(sys.argv[1])
    made, gun = build(library, Path(sys.argv[2]))
    if "--guarda" in sys.argv:
        preview(library, made, gun, sys.argv[sys.argv.index("--guarda") + 1])
