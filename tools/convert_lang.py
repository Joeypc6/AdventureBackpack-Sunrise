"""Convert Adventure Backpack 2's Java .lang files to 26.3 JSON lang files.

Keeps every Java key as is and adds the 26.3 keys for every item, block, entity and fluid id.
Usage: python -I tools/convert_lang.py <java lang dir> <out lang dir>
"""
import json
import re
import sys
from pathlib import Path

NS = "adventurebackpack"
# 26.3 key -> Java key
EXTRA = {}
for path, java in {
    "machete": "machete", "clockwork_crossbow": "clockworkCrossbow", "adventure_hat": "adventureHat",
    "adventure_suit": "adventureSuit", "adventure_pants": "adventurePants", "piston_boots": "pistonBoots",
    "copter_pack": "copterPack", "coal_jetpack": "coalJetpack", "adventure_backpack": "adventureBackpack",
    "backpack_hose": "backpackHose", "melon_juice_bottle": "melonJuiceBottle", "sleeping_bag": "sleepingBag",
    "backpack_tank": "backpackTank", "hose_head": "hoseHead", "machete_handle": "macheteHandle",
    "copter_engine": "copterEngine", "copter_blades": "copterBlades", "inflatable_boat": "inflatableBoat",
    "inflatable_boat_motorized": "inflatableBoatMotorized", "hydro_blades": "hydroBlades",
}.items():
    EXTRA[f"item.{NS}.{path}"] = f"item.{NS}:{java}.name"
EXTRA[f"block.{NS}.block_backpack"] = "blockAdventureBackpack.name"
EXTRA[f"block.{NS}.block_sleeping_bag"] = "blockSleepingBag.name"
EXTRA[f"block.{NS}.block_camp_fire"] = "blockCampFire.name"
EXTRA[f"entity.{NS}.inflatable_boat"] = f"entity.{NS}.inflatableBoat.name"
EXTRA[f"entity.{NS}.rideable_spider"] = f"entity.{NS}.rideableSpider.name"
EXTRA[f"fluid_type.{NS}.milk"] = "fluid.milk"
EXTRA[f"fluid_type.{NS}.melon_juice"] = "fluid.melonJuice"
EXTRA[f"fluid_type.{NS}.mushroom_stew"] = "fluid.mushrromstew"
# key binding labels / category (26.3 key mapping translation keys follow the Java ones)
EXTRA[f"key.{NS}.open_inventory"] = "keys.adventureBackpack.openInventory"
EXTRA[f"key.{NS}.toggle_actions"] = "keys.adventureBackpack.toggleActions"
EXTRA[f"key.category.{NS}"] = "keys.adventureBackpack.category"


def read(p: Path) -> str:
    raw = p.read_bytes()
    if raw.startswith(b"\xef\xbb\xbf"):
        raw = raw[3:]
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("latin-1")


def parse(text: str) -> dict:
    out = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        v = re.sub(r"[\\]u([0-9a-fA-F]{4})", lambda m: chr(int(m.group(1), 16)), v)
        out[k.strip()] = v.strip()
    return out


def main(src: Path, dst: Path):
    dst.mkdir(parents=True, exist_ok=True)
    for f in sorted(src.glob("*.lang")):
        d = parse(read(f))
        out = dict(d)
        for k, java in EXTRA.items():
            if java in d:
                out[k] = d[java]
        out.setdefault(f"{NS}.guide.title", "Adventure Backpack")
        if "itemGroup.adventurebackpack" in d:
            out[f"itemGroup.{NS}"] = d["itemGroup.adventurebackpack"]
        name = f.stem.lower()
        # keep keys other workers added by hand (they are not in the Java files)
        target = dst / f"{name}.json"
        if target.exists():
            old = json.loads(target.read_text(encoding="utf-8"))
            out = {**{k: v for k, v in old.items() if k not in out}, **out}
        (dst / f"{name}.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        print(name, len(out), "keys")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
