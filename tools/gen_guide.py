"""Write the GuideME (W) guide: assets/adventurebackpack/ae2guide/*.md and guide.json.

The skins pages are generated from src/types.rs (the 77 types), the lang file and the skin recipes.
Run from the mod root: python -I tools/gen_guide.py
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "adventurebackpack" / "ae2guide"
NS = "adventurebackpack"
lang = json.loads((ROOT / "assets" / NS / "lang" / "en_us.json").read_text(encoding="utf-8"))
types = re.findall(r'id: "([a-z_]+)", meta: (\d+), skin: "(\w+)", special: (true|false), removal: (true|false), '
                   r'tile: (true|false), night_vision: (true|false)', (ROOT / "src" / "types.rs").read_text(encoding="utf-8"))
assert len(types) == 77, len(types)


def skin_name(i):
    return lang[f"adventurebackpack:skin.name.{i}"]


def pretty(item_id):
    n = item_id.split(":")[1]
    return n.replace("_", " ").capitalize()


def page(name, title, body, items=(), position=0, icon="adventure_backpack", parent="index.md"):
    fm = ["---", "navigation:", f"  title: {title}"]
    if parent:
        fm.append(f"  parent: {parent}")
    fm += [f"  position: {position}", f"  icon: {icon}"]
    if items:
        fm.append("item_ids:")
        fm += [f"- {NS}:{i}" for i in items]
    fm.append("---")
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / name).write_text("\n".join(fm) + f"\n\n# {title}\n\n" + body.strip() + "\n", encoding="utf-8")


def recipes(*ids):
    return "\n".join(f'<RecipeFor id="{NS}:{i}" />' for i in ids)


# ---- index
(OUT).mkdir(parents=True, exist_ok=True)
(OUT / "guide.json").write_text(json.dumps({"title": f"{NS}.guide.title", "start": "index.md"}, indent=1) + "\n",
                                encoding="utf-8")
(OUT / "index.md").write_text(f"""---
navigation:
  title: Adventure Backpack
  position: 0
  icon: adventure_backpack
---

# Adventure Backpack

A backpack you wear, with two fluid tanks, tool slots and a crafting grid, in 77 skins. Some skins do something
special while you wear them. Next to it: a copter pack, a coal jetpack, a hose, a machete and camping gear.

- [The Adventure Backpack](backpack.md): wear it, open it, place it
- [Skins](skins.md): all 77 types, and [how to craft each one](skin_recipes.md)
- [Abilities](abilities.md): what the special backpacks do
- [Copter Pack](copter_pack.md) and [Coal Jetpack](coal_jetpack.md): fly
- [Hose](hose.md): fill and empty the tanks
- [Keys](keys.md)
- [Sleeping Bag](sleeping_bag.md) and [Camp Fire](camp_fire.md): rest and respawn
- [Inflatable Boat](inflatable_boat.md)
- [Machete](machete.md), [Clockwork Crossbow](clockwork_crossbow.md), [Adventurer's Gear](adventure_armor.md) and
  [Piston Boots](piston_boots.md)
- [Fluids](fluids.md) and [Melon Juice Bottle](melon_juice_bottle.md)
- [Crafting Components](components.md)

<RecipeFor id="{NS}:adventure_backpack" />
""", encoding="utf-8")

# ---- backpack
page("backpack.md", "The Adventure Backpack", """
Craft a backpack, then **right-click the air** with it in hand to open it. Press the *Shoulder Backpack* button in
its screen to put it on your back. It shows on your back and keeps everything inside. The button on the worn pack
takes it off again.

While you wear it, open it with the *Open Inventory* key (see [Keys](keys.md)); **sneak** and use the key to open
the one in your hand. It has:

- 48 item slots,
- a **left and a right tank**, 4 buckets each, filled and emptied through the bucket slots beside them,
- two **tool slots**, a small crafting grid and a button for the [sleeping bag](sleeping_bag.md).

While you wear the pack, **sneak and scroll the mouse wheel** with a tool from the tool slots in hand to swap it
for the next one (*tool cycling*; turn it off with the Toggle Actions key). Hover the item to see the slots used
and the tanks.

**Right-click a block** with the pack in hand to place it. Right-click the placed block to open it, or **sneak and
right-click** it to put it on. A placed backpack keeps its items, tanks and skin when you break it.

If you die, the worn pack is placed near where you died, unless the server turned that off or you keep your
inventory.

Every skin looks different, and some do something special: see [Skins](skins.md) and [Abilities](abilities.md).

""" + recipes("adventure_backpack"), items=["adventure_backpack", "block_backpack"], position=10)

# ---- skins
rows = []
for i, meta, skin, special, removal, tile, nv in types:
    kind = "special" if special == "true" else ""
    rows.append(f"| {skin_name(i)} | {kind} |")
std = [t for t in types if t[3] == "false"]
spec = [t for t in types if t[3] == "true"]
body = f"""
There are 77 types. Every type is the same backpack in a different skin: craft one by putting a standard backpack in
the middle of the crafting grid, with the skin's items around it (see [Skin Recipes](skin_recipes.md)). The
backpack's items come along; the skin changes.

The standard backpack is crafted from leather, a gold ingot, two backpack tanks, a sleeping bag and a chest.

**Special backpacks** ({len(spec)}) do something while worn: """ + ", ".join(skin_name(t[0]) for t in spec) + """.
See [Abilities](abilities.md).

**Plain skins** (""" + str(len(std)) + """): """ + ", ".join(skin_name(t[0]) for t in std) + """.

Some skins can't be crafted: **Pigman** (a worn Pig backpack hit by lightning, or found in desert temples) and
**Electric** (a worn Diamond backpack hit by lightning). **Bat** (dungeons and mineshafts) and **Iron Golem**
(village blacksmiths) are found in chests. **Deluxe** only exists in the creative tab.
"""
page("skins.md", "Skins", body, position=20)

# ---- skin recipes
names = {}
lines = ["| Skin | Rows of the crafting grid, top to bottom |", "|---|---|"]


def label(ing):
    if isinstance(ing, list):
        return " or ".join(pretty(x) for x in ing)
    if ing.startswith("#"):
        return ing[1:].split(":")[1].replace("_", " ").capitalize()
    return pretty(ing)


for f in sorted((ROOT / "data" / NS / "recipe").glob("backpack_*.json")):
    r = json.loads(f.read_text(encoding="utf-8"))
    if r["type"] != f"{NS}:backpack_skin":
        continue
    rows = []
    for row in r["pattern"]:
        rows.append(", ".join("**Backpack**" if c == "a" else ("empty" if c == " " else label(r["key"][c])) for c in row))
    lines.append(f"| {skin_name(r['skin'])} | " + " / ".join(rows) + " |")
page("skin_recipes.md", "Skin Recipes", """
Put a backpack in the **middle** of the crafting grid and the other items around it, as listed (any backpack
works). The result keeps the backpack's items, but not its fluids.

Crafting the Dragon backpack does not use up the dragon egg unless the server's config says so.

""" + "\n".join(lines), position=21, parent="skins.md")

# ---- abilities
page("abilities.md", "Abilities", """
These backpacks do something while you **wear** them. Servers can turn abilities off, which makes every skin
cosmetic.

| Backpack | What it does |
|---|---|
| Bat | Night vision. Toggle it with sneak + the Toggle Actions key. |
| Squid | Water breathing and night vision while you are under water. |
| Pigman | Fire resistance. |
| Dragon | Night vision, fire resistance, Regeneration and Strength II. |
| Rainbow | Speed. Eat a golden apple and the Nyan song plays for 2.5 minutes: you run and jump much faster and leave a rainbow. |
| Sunflower | Feeds you slowly while you stand in daylight under the sky. |
| Cactus | Fills both tanks with water in rain (and faster in water). Also when placed, in rain. |
| Melon | Like Cactus, but fills with melon juice. |
| Cow | Eats wheat from the backpack and makes milk: 16 wheat fill 1 bucket. |
| Mooshroom | Like Cow, but makes mushroom stew. |
| Chicken | Lays an egg now and then. |
| Pig | Oinks now and then. Lightning turns it into a Pigman. |
| Slime | Slides when you stop, makes slimy steps, and a speed boost on full-moon nights. |
| Creeper | Hisses when you sneak near another player. Explodes when you die. |
| Ocelot | Creepers stay away from you. |
| Wolf | Angry wolves forget about you. |
| Horse | Your tamed horses follow you. |
| Spider | Right-click a spider to tame it and ride it; it climbs walls and jumps with the jump key. |
| Skeleton | Shoot a bow with arrows taken from the backpack. |
| Iron Golem | No fall damage. |
| Blaze | Cosmetic. |

The Bat, Squid, Pigman, Dragon and Rainbow effects end when you take the backpack off.

See [Skins](skins.md) for the list and [Keys](keys.md) for the Toggle Actions key.
""", position=30)

# ---- copter
page("copter_pack.md", "Copter Pack", """
A back-worn helicopter. Open it in hand and press its Shoulder button (like the [backpack](backpack.md)), fill its
tank with a fuel through the bucket slots, and turn it on with sneak + the Toggle Actions key.

- **Normal mode**: hold jump to climb, release to sink slowly. It cannot fly under water.
- **Hover mode** (Toggle Actions key while flying): it holds your height.

The tank holds 16 buckets. Each fuel burns at its own rate: biodiesel, bioethanol, creosote, fuel, oil, rocket fuel
and **lava** are some of them; a rate and fuel list is set in the config. Above a height the lift weakens.

Open its tank screen with the Open Inventory key while you wear it. You can wear one back item at a time: a copter
pack, a backpack **or** a jetpack.

""" + recipes("copter_pack"), items=["copter_pack"], position=40, icon="copter_pack")

# ---- jetpack
page("coal_jetpack.md", "Coal Jetpack", """
A steam jetpack. Put coal (or another fuel) in the fuel slot and water in the water tank. The fuel heats a boiler;
once it passes 100 degrees, water turns into steam, and steam lifts you. Hold jump to rise; maximum altitude is
185 meters.

- Turn it on with sneak + the Toggle Actions key.
- The durability bar shows the **temperature**.
- Too hot with no water and it leaks steam.

The water tank holds 8 buckets, the steam tank 16. Open it with the Open Inventory key while you wear it.

""" + recipes("coal_jetpack"), items=["coal_jetpack"], position=50, icon="coal_jetpack")

# ---- hose
page("hose.md", "Backpack Hose", """
The hose works with the tanks of the backpack you wear. Hold it:

- **Suck** mode: right-click a fluid source to pull the fluid into the tank.
- **Spill** mode: right-click to pour the tank's fluid out.
- **Drink** mode: right-click to drink what the tank holds, like milk, melon juice or mushroom stew.

Change the active tank with the Toggle Actions key, and the mode with the **mouse wheel** while you sneak and hold it.
Without a worn backpack it does nothing.

Put the hose in a pack's bucket-out slot to **empty** the matching tank. The fluid is lost.

The nozzle is crafted first.

""" + recipes("backpack_hose", "hose_head"), items=["backpack_hose", "hose_head"], position=60, icon="backpack_hose")

page("melon_juice_bottle.md", "Melon Juice Bottle", """
A melon slice and a water bottle make a bottle of melon juice. Drink it to restore hunger. See also [melon juice](fluids.md).

""" + recipes("melon_juice_bottle"), items=["melon_juice_bottle"], position=75, icon="melon_juice_bottle")

page("fluids.md", "Fluids", """
The backpack's tanks hold any fluid. Three fluids belong to the mod:

- **Milk**: from the Cow backpack, or from a milk bucket.
- **Melon Juice**: from the Melon backpack, or a melon juice bottle.
- **Mushroom Stew**: from the Mooshroom backpack.

Use the [hose](hose.md) in drink mode to drink them from a tank.
""", position=70)

page("keys.md", "Keys", """
Two keys, both **unbound** until you set them in the controls menu (category *Adventure Backpack*):

| Key | What it does |
|---|---|
| **Open Inventory** | Opens the worn backpack, copter pack or jetpack. Sneak: opens the one in your hand. |
| **Toggle Actions** | Backpack: tool cycling on or off (sneak: night vision on a Bat, Squid or Dragon pack). Copter: hover mode (sneak: on or off). Jetpack: sneak turns it on or off. Hose in hand: switch the tank. |

Also: the mouse wheel changes the hose mode, and swaps tools while you sneak with a backpack on.
""", position=80)

# ---- sleeping bag, camp fire
page("sleeping_bag.md", "Sleeping Bag", """
A rolled-up bed that lives in your backpack. Craft it for the standard backpack, then use the **sleeping bag button**
in the screen of the backpack you wear to roll it out where you stand; right-click it to sleep, and the bag is packed
away when you wake up. The backpack is placed beside it.

Sleeping in a bag does not move your spawn point: your old spawn comes back when you wake up.

""" + recipes("sleeping_bag"), items=["sleeping_bag", "block_sleeping_bag"], position=90, icon="sleeping_bag")

page("camp_fire.md", "Camp Fire", """
A small fire that gives light. Sleep in a bed or [sleeping bag](sleeping_bag.md) within eight blocks of one and it
is remembered. If the server turned *campfire spawn* on (off by default), you come back to it when you die.

""" + recipes("block_camp_fire"), items=["block_camp_fire"], position=100, icon="block_camp_fire")

page("inflatable_boat.md", "Inflatable Boat", """
A boat that packs into your pocket. Right-click water to set it afloat. A motorized version is made from a boat, a
[copter engine](components.md) and hydro blades; that recipe is off by default.

""" + recipes("inflatable_boat"), items=["inflatable_boat", "inflatable_boat_motorized", "hydro_blades"],
     position=110, icon="inflatable_boat")

page("machete.md", "Machete", """
A sturdy blade for cutting plants fast: leaves, grass, flowers, cacti, melons, pumpkins, hay, wool and cobwebs break
quickly, and leaves go fastest. Craft the handle first.

""" + recipes("machete", "machete_handle"), items=["machete", "machete_handle"], position=120, icon="machete")

page("clockwork_crossbow.md", "Clockwork Crossbow", """
A crossbow that winds itself. Right-click to fire an arrow at once; it takes a second to reload. Arrows come from
your inventory; with none left, it tells you.

""" + recipes("clockwork_crossbow"), items=["clockwork_crossbow"], position=130, icon="clockwork_crossbow")

page("adventure_armor.md", "Adventurer's Gear", """
A leather fedora, suit and pants for the proper adventurer.

""" + recipes("adventure_hat", "adventure_suit", "adventure_pants"),
     items=["adventure_hat", "adventure_suit", "adventure_pants"], position=140, icon="adventure_hat")

page("piston_boots.md", "Piston Boots", """
Boots with pistons. They make you jump higher, let you fall from up to 8 blocks without damage, and step up whole
blocks while you walk (if the server allows).

""" + recipes("piston_boots"), items=["piston_boots"], position=150, icon="piston_boots")

page("components.md", "Crafting Components", """
Parts for the larger items:

- **Backpack Tank**: in the standard backpack, the copter pack and the coal jetpack.
- **Copter Engine** and **Copter Blades**: in the copter pack.
- **Hydro Blades**: for the motorized [inflatable boat](inflatable_boat.md).
- **Hose Nozzle**: in the [hose](hose.md).
- **Machete Handle**: in the [machete](machete.md).
- **Sleeping Bag**: see [Sleeping Bag](sleeping_bag.md).

""" + recipes("backpack_tank", "copter_engine", "copter_blades"),
     items=["backpack_tank", "copter_engine", "copter_blades"], position=160, icon="backpack_tank")

print(len(list(OUT.glob("*.md"))), "pages")
