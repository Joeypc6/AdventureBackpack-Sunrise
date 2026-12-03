"""Generate Adventure Backpack 2's 26.3 recipes from Java's ModRecipes + BackpackRecipesList (config defaults).

Writes data/adventurebackpack/recipe/*.json and src/recipe_ingredients.rs (the ingredient ids the skin recipe kind
resolves at registration). Run from the mod root: python -I tools/gen_recipes.py

Ingredient mapping (Java 1.7.10 -> 26.3):
- a Block in a recipe matches any metadata (wildcard): wool -> #minecraft:wool, planks -> #minecraft:planks,
  carpet -> #minecraft:wool_carpets, sand -> #minecraft:sand; a block with one variant keeps its item;
- an Item matches damage 0 only (dye 0 = ink sac, fish 0 = cod, coal 0 = coal);
- ore dictionary names -> the vanilla item (ingotGold = gold ingot, blockGlass = glass, plankWood = #minecraft:planks).
"""
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "adventurebackpack" / "recipe"
NS = "adventurebackpack"
M = "minecraft:"

WOOL = "#minecraft:wool"
PLANKS = "#minecraft:planks"
BACKPACK = f"{NS}:adventure_backpack"
COLORS = ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan",
          "purple", "blue", "brown", "green", "red", "black"]


def wool(meta):
    return f"{M}{COLORS[meta]}_wool"


def i(name):
    return M + name


used_items = set()
used_tags = set()


def note(ing):
    for x in ing if isinstance(ing, list) else [ing]:
        if x.startswith("#"):
            used_tags.add(x[1:])
        else:
            used_items.add(x)
    return ing


def write(name, data):
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.json").write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def shaped(name, pattern, key, result, count=1, category="misc"):
    write(name, {
        "type": "minecraft:crafting_shaped",
        "category": category,
        "key": key,
        "pattern": pattern,
        "result": {"id": result, "count": count} if count != 1 else {"id": result},
    })


def shapeless(name, ingredients, result, category="misc"):
    write(name, {"type": "minecraft:crafting_shapeless", "category": category, "ingredients": ingredients,
                 "result": {"id": result}})


def mod(x):
    return f"{NS}:{x}"


# ---- ModRecipes.init (non-dreamcraft, Java's default config: everything on except recipeInflatableBoatM)
if OUT.exists():
    shutil.rmtree(OUT)

shaped("saddle", ["LLL", "L L", "I I"], {"L": i("leather"), "I": i("iron_ingot")}, i("saddle"), category="equipment")
shaped("block_camp_fire", [" S ", "SxS", "ccc"], {"S": i("stick"), "x": i("coal"), "c": i("cobblestone")},
       mod("block_camp_fire"))
shaped("copter_pack", ["WBW", "TEI", "CDI"],
       {"W": PLANKS, "B": mod("copter_blades"), "T": mod("backpack_tank"), "E": mod("copter_engine"),
        "C": i("green_dye"), "D": i("diamond"), "I": i("iron_ingot")}, mod("copter_pack"), category="equipment")
shaped("coal_jetpack", ["SWT", "GIG", "FWS"],
       {"W": PLANKS, "G": i("gold_ingot"), "I": i("iron_ingot"), "S": i("stone"), "F": i("furnace"),
        "T": mod("backpack_tank")}, mod("coal_jetpack"), category="equipment")
shaped("machete_handle", ["YIY", "BSB", "RbR"],
       {"Y": i("yellow_dye"), "B": i("lapis_lazuli"), "R": i("red_dye"), "b": i("ink_sac"), "I": i("iron_ingot"),
        "S": i("stick")}, mod("machete_handle"))
shaped("machete", [" I ", " I ", " H "], {"I": i("iron_ingot"), "H": mod("machete_handle")}, mod("machete"),
       category="equipment")
shaped("clockwork_crossbow", ["BA ", "SW "],
       {"B": i("bow"), "A": i("arrow"), "S": i("stick"), "W": PLANKS}, mod("clockwork_crossbow"),
       category="equipment")
shaped("adventure_hat", ["nC ", "LLL"],
       {"n": i("gold_nugget"), "C": i("leather_helmet"), "L": i("leather")}, mod("adventure_hat"),
       category="equipment")
shaped("adventure_suit", ["LWL", "LVL"],
       {"V": i("leather_chestplate"), "W": WOOL, "L": i("leather")}, mod("adventure_suit"), category="equipment")
shaped("adventure_pants", ["LVL", "LWL"],
       {"V": i("leather_leggings"), "W": WOOL, "L": i("leather")}, mod("adventure_pants"), category="equipment")
shaped("piston_boots", [" B ", "PSP"],
       {"B": i("leather_boots"), "P": i("piston"), "S": i("slime_ball")}, mod("piston_boots"), category="equipment")
# Melon Juice Bottle: a melon slice and a water bottle (Items.potionitem damage 0)
shapeless("melon_juice_bottle", [i("melon_slice"), {
    "type": "neoforge:components", "items": i("potion"),
    "components": {"minecraft:potion_contents": {"potion": i("water")}}}], mod("melon_juice_bottle"))
shaped("hose_head", [" G ", "ILI"], {"G": i("gold_ingot"), "I": i("iron_ingot"), "L": i("lever")}, mod("hose_head"))
shaped("backpack_hose", ["NGG", "  G"], {"N": mod("hose_head"), "G": i("green_dye")}, mod("backpack_hose"))
shaped("sleeping_bag", ["  X", "CCC"], {"X": WOOL, "C": "#minecraft:wool_carpets"}, mod("sleeping_bag"))
shaped("backpack_tank", ["GIG", "GGG", "GIG"], {"G": i("glass"), "I": i("iron_ingot")}, mod("backpack_tank"))
shaped("copter_engine", ["IGI", "PCP", "FOF"],
       {"I": i("iron_ingot"), "G": i("gold_ingot"), "P": i("piston"), "F": i("furnace"), "C": i("cauldron"),
        "O": i("obsidian")}, mod("copter_engine"))
shaped("copter_blades", ["III", " F ", " F "], {"I": i("iron_ingot"), "F": i("oak_fence")}, mod("copter_blades"))
shaped("inflatable_boat", ["w w", "sws"], {"w": WOOL, "s": "#minecraft:sand"}, mod("inflatable_boat"))
# recipeInflatableBoatM defaults to false: the motorized boat and hydro blades recipes are not generated.

# ---- The standard backpack (BackpackRecipesList.Standard); a plain recipe, no backpack ingredient.
shaped("backpack_standard", ["LGL", "TCT", "LSL"],
       {"L": i("leather"), "G": i("gold_ingot"), "T": mod("backpack_tank"), "S": mod("sleeping_bag"),
        "C": i("chest")}, BACKPACK)

# ---- The skin recipes: a standard backpack ('a', any backpack) surrounded by the skin's items.
COVERED = ["XXX", "XaX", "XXX"]


def cov(item):
    return COVERED, {"X": item, "a": BACKPACK}


skins = {}  # skin id -> (pattern, key)
D = lambda n: i(n)
skins["black"] = cov(wool(15))
skins["blaze"] = (["BFB", "BaB", "PLP"], {"B": D("blaze_rod"), "F": D("fire_charge"), "a": BACKPACK,
                                           "P": D("blaze_powder"), "L": D("lava_bucket")})
skins["blue"] = cov(wool(11))
# note: 'D' has no key in Java's bookshelf recipe, so that cell is an empty slot (a null ingredient).
skins["bookshelf"] = (["B B", "BaB", "bbb"], {"B": D("bookshelf"), "a": BACKPACK, "b": D("book")})
skins["brown"] = cov(wool(12))
skins["brown_mushroom"] = cov(D("brown_mushroom"))
skins["cactus"] = (["CGC", "CaC", "SSS"], {"C": D("cactus"), "G": D("green_dye"), "a": BACKPACK,
                                            "S": "#minecraft:sand"})
skins["cake"] = (["ECE", "WaW", "SmS"], {"a": BACKPACK, "E": D("egg"), "C": D("cake"), "W": D("wheat"),
                                          "S": D("sugar"), "m": D("milk_bucket")})
skins["modded_network"] = (["EEE", "DaD", "DDD"], {"a": BACKPACK, "E": D("emerald"), "D": D("diamond")})
skins["chest"] = (["CWC", "WaW", "CWC"], {"C": D("chest"), "W": PLANKS, "a": BACKPACK})
skins["chicken"] = (["FnF", "FaF", "nEn"], {"F": D("feather"), "n": D("gold_nugget"), "a": BACKPACK, "E": D("egg")})
skins["coal"] = (["cCc", "CaC", "ccc"], {"c": D("coal"), "C": D("coal_block"), "a": BACKPACK})
skins["cookie"] = (["cCc", "WaW", "ccc"], {"c": D("cookie"), "C": D("cocoa_beans"), "W": D("wheat"), "a": BACKPACK})
skins["cow"] = (["BLB", "BaB", "LML"], {"B": D("beef"), "a": BACKPACK, "L": D("leather"), "M": D("milk_bucket")})
# Creeper: the 'N' and 'T' cells are both TNT; 'D' (a stray char in Java's comment) is not part of the pattern.
skins["creeper"] = (["GHG", "GaG", "TNT"], {"G": D("gunpowder"), "H": D("creeper_head"), "a": BACKPACK,
                                             "T": D("tnt"), "N": D("tnt")})
skins["cyan"] = cov(wool(9))
skins["diamond"] = (["GDG", "GaG", "GdG"], {"G": D("glass"), "D": D("diamond_block"), "a": BACKPACK,
                                             "d": D("diamond")})
skins["dragon"] = (["EDE", "OaO", "POP"], {"E": D("end_stone"), "D": D("dragon_egg"), "O": D("obsidian"),
                                            "a": BACKPACK, "P": D("ender_pearl")})
skins["egg"] = cov(D("egg"))
skins["emerald"] = (["GEG", "GaG", "eGe"], {"G": D("glass"), "E": D("emerald_block"), "a": BACKPACK,
                                             "e": D("emerald")})
skins["end"] = (["eEe", "EaE", "eEe"], {"E": D("end_stone"), "e": D("ender_eye"), "a": BACKPACK})
skins["enderman"] = (["PXP", "XaX", "PXP"], {"X": wool(15), "P": D("ender_pearl"), "a": BACKPACK})
skins["ghast"] = (["GFG", "TaT", "GTG"], {"G": D("ghast_tear"), "F": D("fire_charge"), "T": D("gunpowder"),
                                           "a": BACKPACK})
skins["glowstone"] = (["GgG", "GaG", "GgG"], {"G": D("glowstone"), "g": D("glowstone_dust"), "a": BACKPACK})
skins["gold"] = (["FGF", "FaF", "gFg"], {"F": D("glass"), "G": D("gold_block"), "a": BACKPACK,
                                          "g": D("gold_ingot")})
skins["gray"] = cov(wool(7))
skins["green"] = cov(wool(13))
skins["haybale"] = cov(D("hay_block"))
skins["iron"] = (["GIG", "GaG", "iGi"], {"G": D("glass"), "I": D("iron_block"), "a": BACKPACK,
                                          "i": D("iron_ingot")})
skins["lapis"] = (["GLG", "GaG", "lGl"], {"G": D("glass"), "L": D("lapis_block"), "l": D("lapis_lazuli"),
                                           "a": BACKPACK})
skins["leather"] = cov(D("leather"))
skins["light_blue"] = cov(wool(3))
skins["light_gray"] = cov(wool(8))
skins["lime"] = cov(wool(5))
skins["magenta"] = cov(wool(2))
skins["magma_cube"] = (["MLM", "MaM", "MLM"], {"M": D("magma_cream"), "a": BACKPACK, "L": D("lava_bucket")})
skins["melon"] = (["mMm", "mam", "msm"], {"m": D("melon_slice"), "M": D("melon"), "a": BACKPACK,
                                           "s": D("melon_seeds")})
skins["mooshroom"] = (["SRL", "BaB", "LRS"], {"R": D("red_mushroom"), "B": D("brown_mushroom"), "a": BACKPACK,
                                               "S": D("mushroom_stew"), "L": D("mycelium")})
skins["nether"] = (["QwQ", "NaN", "QLQ"], {"Q": D("quartz"), "N": D("netherrack"), "w": D("nether_wart"),
                                            "L": D("lava_bucket"), "a": BACKPACK})
skins["obsidian"] = cov(D("obsidian"))
skins["ocelot"] = (["FYF", "YaY", "FYF"], {"F": D("cod"), "Y": wool(4), "a": BACKPACK})
skins["orange"] = cov(wool(1))
skins["pig"] = cov(D("porkchop"))
skins["pink"] = cov(wool(6))
skins["pumpkin"] = (["PPP", "PaP", "PsP"], {"P": D("pumpkin"), "a": BACKPACK, "s": D("pumpkin_seeds")})
skins["purple"] = cov(wool(10))
skins["quartz"] = (["QqQ", "qaq", "QqQ"], {"Q": [D("quartz_block"), D("chiseled_quartz_block"), D("quartz_pillar")],
                                            "q": D("quartz"), "a": BACKPACK})
skins["rainbow"] = (["RCP", "OaB", "YGF"], {"R": D("red_dye"), "O": D("orange_dye"), "Y": D("yellow_dye"),
                                             "G": D("lime_dye"), "F": D("cyan_dye"), "B": D("blue_dye"),
                                             "P": D("purple_dye"), "C": D("music_disc_cat"), "a": BACKPACK})
skins["red"] = cov(wool(14))
skins["red_mushroom"] = cov(D("red_mushroom"))
skins["redstone"] = (["rRr", "RaR", "rRr"], {"R": D("redstone_block"), "r": D("redstone"), "a": BACKPACK})
skins["sandstone"] = (["CSC", "SaS", "CSC"], {"S": D("sandstone"), "C": D("chiseled_sandstone"), "a": BACKPACK})
skins["sheep"] = (["WPW", "WaW", "WWW"], {"W": wool(0), "P": wool(6), "a": BACKPACK})
skins["skeleton"] = (["BSB", "bab", "BAB"], {"B": D("bone"), "S": D("skeleton_skull"), "b": D("bow"),
                                              "A": D("arrow"), "a": BACKPACK})
skins["slime"] = cov(D("slime_ball"))
skins["snow"] = (["III", "SaS", "sSs"], {"I": D("ice"), "S": D("snow_block"), "s": D("snowball"), "a": BACKPACK})
skins["spider"] = (["ESE", "LaL", "ESE"], {"E": D("spider_eye"), "S": D("string"), "L": D("ladder"),
                                            "a": BACKPACK})
skins["white"] = cov(wool(0))
skins["wither"] = (["SSS", "sas", "NsD"], {"S": D("wither_skeleton_skull"), "s": D("soul_sand"),
                                            "N": D("nether_star"), "D": D("diamond"), "a": BACKPACK})
skins["wither_skeleton"] = (["BsB", "SaS", "CBC"], {"B": D("bone"), "S": D("stone_sword"), "a": BACKPACK,
                                                     "C": D("coal"), "s": D("wither_skeleton_skull")})
skins["wolf"] = (["BWB", "WaW", "BWB"], {"B": D("bone"), "W": wool(0), "a": BACKPACK})
skins["yellow"] = cov(wool(4))
skins["zombie"] = (["FSF", "FaF", "FFF"], {"F": D("rotten_flesh"), "S": D("zombie_head"), "a": BACKPACK})
skins["carrot"] = cov(D("carrot"))
skins["silverfish"] = (["CGC", "CaC", "CGC"], {"a": BACKPACK, "G": wool(8), "C": D("cracked_stone_bricks")})
skins["sunflower"] = cov(D("sunflower"))
skins["horse"] = (["LSL", "XaX", "LXL"], {"L": D("leather"), "S": D("saddle"), "X": D("hay_block"),
                                           "a": BACKPACK})
skins["overworld"] = (["BBB", "GaG", "CCC"], {"B": wool(3), "G": D("grass_block"), "a": BACKPACK,
                                               "C": D("cobblestone")})
skins["squid"] = (["BIB", "IaI", "BIB"], {"a": BACKPACK, "B": wool(11), "I": D("ink_sac")})
skins["sponge"] = cov(D("sponge"))
skins["villager"] = (["LGL", "DaD", "CEC"], {"L": D("oak_log"), "G": D("glass"), "D": D("oak_door"), "a": BACKPACK,
                                              "C": D("cobblestone"), "E": D("emerald_block")})

for skin, (pattern, key) in skins.items():
    for v in key.values():
        note(v)
    write(f"backpack_{skin}", {
        "type": f"{NS}:backpack_skin",
        "skin": skin,
        "pattern": pattern,
        "key": key,
    })

# ---- src/recipe_ingredients.rs
items = sorted(used_items | {BACKPACK})
tags = sorted(used_tags)
rs = ["//! The ingredient ids of the backpack skin recipes (`data/adventurebackpack/recipe/backpack_*.json`).",
      "//! Generated by tools/gen_recipes.py: the recipe kind resolves them at registration, since its callbacks get no",
      "//! host. A unit test checks every skin recipe only names ids listed here.", "",
      "pub(crate) const ITEMS: &[&str] = &["]
rs += [f'    "{x}",' for x in items]
rs += ["];", "", "pub(crate) const TAGS: &[&str] = &["]
rs += [f'    "{x}",' for x in tags]
rs += ["];", ""]
(ROOT / "src" / "recipe_ingredients.rs").write_text("\n".join(rs), encoding="utf-8")
print(len(skins), "skin recipes,", len(list(OUT.glob("*.json"))), "recipe files,", len(items), "items,", len(tags), "tags")
