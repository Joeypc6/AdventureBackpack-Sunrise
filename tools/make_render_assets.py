"""Worker B's assets: the backpack skins, the copter/jetpack model textures, and the item models of the backpack
(77 skins + holidays, ModelBackpackBlock's boxes as 3D item models), copter pack, coal jetpack and hose.

Run from anywhere: python tools/make_render_assets.py
Reads the Java resources in deps/adventurebackpack-src, writes under assets/adventurebackpack/.
Requires Pillow to re-encode upstream JPEG textures that have a .png name.
"""
import json
import os
import re
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = os.path.dirname(HERE)
SRC = os.path.join(os.path.dirname(PORT), "deps", "adventurebackpack-src", "src", "main", "resources", "assets", "adventurebackpack")
OUT = os.path.join(PORT, "assets", "adventurebackpack")

HOLIDAYS = {"NewYear": "new_year", "Shuttle": "shuttle", "Valentines": "valentines", "Patrick": "patrick",
            "Fools": "fools", "USA": "usa", "Bolivar": "bolivar", "Christmas": "christmas"}


def types():
    """(id, skin) from src/types.rs, in its order."""
    text = open(os.path.join(PORT, "src", "types.rs"), encoding="utf-8").read()
    return re.findall(r'BackpackType \{ id: "([a-z_]+)", meta: \d+, skin: "([A-Za-z]+)"', text)


def write_json(rel, obj):
    path = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(obj, f, indent=2)
        f.write("\n")


def copy(src_rel, dst_rel):
    src = os.path.join(SRC, "textures", src_rel)
    dst = os.path.join(OUT, "textures", dst_rel)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with open(src, "rb") as texture:
        signature = texture.read(3)
    if dst.endswith(".png") and signature == b"\xff\xd8\xff":
        from PIL import Image

        with Image.open(src) as texture:
            texture.save(dst, format="PNG")
    else:
        shutil.copyfile(src, dst)


# ---- ModelBackpackBlock, as (name, tex, pivot, origin, size, children) with tank_y = 0 (the block's).
def P(name, tex, pivot, origin, size, children=()):
    return (name, tex, pivot, origin, size, list(children))


W = lambda n, tex, pivot: P(n, tex, pivot, (0, 0, 0), (1, 8, 1))
BACKPACK = [
    P("main_body", (0, 9), (0, 0, 0), (-5, 0, -3), (10, 9, 5), [
        P("left_strap", (21, 24), (3, 0, -3), (0, 0, -1), (1, 8, 1)),
        P("right_strap", (26, 24), (-4, 0, -3), (0, 0, -1), (1, 8, 1)),
        P("top", (0, 0), (0, 0, -3), (-5, -3, 0), (10, 3, 5)),
        P("bottom", (0, 34), (-5, 9, -3), (0, 0, 0), (10, 1, 4)),
        P("pocket_face", (0, 24), (0, 6.9, 2), (-4, -6, 0), (8, 6, 2)),
    ]),
    P("tank_left_top", (0, 40), (5, 0, -2.5), (0, 0, 0), (4, 1, 4), [
        P("tank_left_bottom", (0, 46), (0, 9, 0), (0, 0, 0), (4, 1, 4), [
            W("w1", (0, 52), (3, -8, 0)), W("w2", (5, 52), (0, -8, 0)),
            W("w3", (10, 52), (0, -8, 3)), W("w4", (15, 52), (3, -8, 3)),
        ]),
    ]),
    P("tank_right_top", (17, 40), (-9, 0, -2.5), (0, 0, 0), (4, 1, 4), [
        P("tank_right_bottom", (17, 46), (0, 9, 0), (0, 0, 0), (4, 1, 4), [
            W("w1", (22, 52), (3, -8, 3)), W("w2", (27, 52), (3, -8, 0)),
            W("w3", (32, 52), (0, -8, 3)), W("w4", (37, 52), (0, -8, 0)),
        ]),
    ]),
    P("bed", (31, 0), (-7, 7, 2), (0, 0, 0), (14, 2, 2), [
        P("srt", (40, 5), (2, -1, 0), (0, 0, 0), (1, 1, 3)),
        P("srm", (38, 10), (2, 0, 2), (0, 0, 0), (2, 3, 1)),
        P("srb", (42, 15), (2, 2, -1), (0, 0, 0), (2, 1, 3)),
        P("slt", (31, 5), (11, -1, 0), (0, 0, 0), (1, 1, 3)),
        P("slm", (31, 10), (10, 0, 2), (0, 0, 0), (2, 3, 1)),
        P("slb", (31, 15), (10, 2, -1), (0, 0, 0), (2, 1, 3)),
    ]),
]
NOSES = {
    "villager": P("villager_nose", (64, 0), (-1, 4, 4), (0, 0, 0), (2, 4, 2)),
    "ocelot": P("ocelot_nose", (74, 0), (-1, 4, 4), (0, 0, 0), (3, 2, 1)),
    "pig": P("pig_nose", (74, 0), (-2, 4, 4), (0, 0, 0), (4, 3, 1)),
}
NOSE_OF = {"pig": "pig", "horse": "pig", "villager": "villager", "iron_golem": "villager", "ocelot": "ocelot"}
TEX_W, TEX_H = 128.0, 64.0


def r(v):
    return round(v, 4)


def element(at, tex, origin, size):
    """A box of the model (y down, front -z) as a block-model element turned 180 degrees about x: X = 8 + x,
    Y = 10 - y, Z = 8 - z, with each face's texture net as ModelPart.Cube lays it out."""
    x0, y0, z0 = (at[i] + origin[i] for i in range(3))
    w, h, d = size
    x1, y1, z1 = x0 + w, y0 + h, z0 + d
    u, v = tex
    u1, u2, u3, u4, u5 = u + d, u + d + w, u + d + 2 * w, u + 2 * d + w, u + 2 * d + 2 * w
    v1, v2 = v + d, v + d + h
    su, sv = 16.0 / TEX_W, 16.0 / TEX_H
    uv = lambda a, b, c, e: [r(a * su), r(b * sv), r(c * su), r(e * sv)]
    return {
        "from": [r(8 + x0), r(10 - y1), r(8 - z1)],
        "to": [r(8 + x1), r(10 - y0), r(8 - z0)],
        "faces": {
            "up": {"uv": uv(u1, v, u2, v1), "texture": "#skin"},
            "down": {"uv": uv(u2, v1, u3, v), "texture": "#skin"},
            "west": {"uv": uv(u, v1, u1, v2), "texture": "#skin"},
            "east": {"uv": uv(u2, v1, u4, v2), "texture": "#skin"},
            "south": {"uv": uv(u1, v1, u2, v2), "texture": "#skin"},
            "north": {"uv": uv(u4, v1, u5, v2), "texture": "#skin"},
        },
    }


def elements(parts, at=(0, 0, 0)):
    out = []
    for (_, tex, pivot, origin, size, children) in parts:
        here = tuple(at[i] + pivot[i] for i in range(3))
        out.append(element(here, tex, origin, size))
        out += elements(children, here)
    return out


DISPLAY = {
    "gui": {"rotation": [30, 225, 0], "translation": [0, 0.5, 0], "scale": [0.6, 0.6, 0.6]},
    "ground": {"rotation": [0, 0, 0], "translation": [0, 3, 0], "scale": [0.3, 0.3, 0.3]},
    "fixed": {"rotation": [0, 180, 0], "translation": [0, 0, 0], "scale": [0.55, 0.55, 0.55]},
    "head": {"rotation": [0, 180, 0], "translation": [0, 0, 0], "scale": [0.6, 0.6, 0.6]},
    "thirdperson_righthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.375, 0.375, 0.375]},
    "thirdperson_lefthand": {"rotation": [75, 45, 0], "translation": [0, 2.5, 0], "scale": [0.375, 0.375, 0.375]},
    "firstperson_righthand": {"rotation": [0, 45, 0], "translation": [0, 1, 0], "scale": [0.4, 0.4, 0.4]},
    "firstperson_lefthand": {"rotation": [0, 225, 0], "translation": [0, 1, 0], "scale": [0.4, 0.4, 0.4]},
}


def main():
    ts = types()
    assert len(ts) == 77, len(ts)
    skins = [(i, s) for (i, s) in ts] + [(snake, java) for (java, snake) in HOLIDAYS.items()]

    # Textures: the skins (entity texture for the worn and placed models; item atlas copy for the item models).
    for (sid, java) in skins:
        copy(f"backpack/{java}.png", f"entity/backpack/{sid}.png")
        copy(f"backpack/{java}.png", f"item/backpack/{sid}.png")
    copy("models/copterPack.png", "entity/copter_pack.png")
    copy("models/coalJetpack.png", "entity/coal_jetpack.png")
    for java, snake in [("copterPack", "copter_pack"), ("coalJetpack", "coal_jetpack"), ("adventureBackpack", "adventure_backpack"),
                        ("hoseLeft", "hose_left"), ("hoseSuck", "hose_suck"), ("hoseSpill", "hose_spill"), ("hoseDrink", "hose_drink")]:
        copy(f"items/{java}.png", f"item/{snake}.png")

    # Backpack item models: a base per nose, a child per skin.
    body = elements(BACKPACK)
    for nose in [None, "pig", "villager", "ocelot"]:
        els = body + (elements([NOSES[nose]]) if nose else [])
        write_json(f"models/item/backpack/base{'_' + nose if nose else ''}.json", {
            "gui_light": "side",
            "textures": {"particle": "#skin"},
            "elements": els,
            "display": DISPLAY,
        })
    for (sid, _java) in skins:
        nose = NOSE_OF.get(sid)
        write_json(f"models/item/backpack/{sid}.json", {
            "parent": f"adventurebackpack:item/backpack/base{'_' + nose if nose else ''}",
            "textures": {"skin": f"adventurebackpack:item/backpack/{sid}"},
        })
    m = lambda path: {"type": "minecraft:model", "model": path}
    write_json("items/adventure_backpack.json", {"model": {
        "type": "minecraft:select",
        "property": "adventurebackpack:backpack_skin",
        "cases": [{"when": sid, "model": m(f"adventurebackpack:item/backpack/{sid}")} for (sid, _) in skins if sid != "standard"],
        "fallback": m("adventurebackpack:item/backpack/standard"),
    }})

    # Copter pack, coal jetpack: Java's flat icons.
    for name in ["copter_pack", "coal_jetpack"]:
        write_json(f"models/item/{name}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"adventurebackpack:item/{name}"}})
        write_json(f"items/{name}.json", {"model": m(f"adventurebackpack:item/{name}")})

    # Hose: ItemHose.getIcon by mode (suck, spill, drink; hoseLeft otherwise).
    for name in ["hose_left", "hose_suck", "hose_spill", "hose_drink"]:
        write_json(f"models/item/{name}.json", {"parent": "minecraft:item/generated", "textures": {"layer0": f"adventurebackpack:item/{name}"}})
    write_json("items/backpack_hose.json", {"model": {
        "type": "minecraft:select",
        "property": "adventurebackpack:hose_mode",
        "cases": [{"when": mode, "model": m(f"adventurebackpack:item/hose_{mode}")} for mode in ["suck", "spill", "drink"]],
        "fallback": m("adventurebackpack:item/hose_left"),
    }})
    print(f"wrote {len(skins)} skins, {len(body)} backpack boxes")


if __name__ == "__main__":
    main()
