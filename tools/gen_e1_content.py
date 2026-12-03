"""Writes worker E1's data and asset JSON for the Adventure Backpack port (items, blocks, models, equipment)."""
import json, os, sys

ROOT = sys.argv[1]
NS = "adventurebackpack"
DATA = os.path.join(ROOT, "data", NS)
ASSETS = os.path.join(ROOT, "assets", NS)


def w(path, obj):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(obj, f, indent=1)
        f.write("\n")


def item(name, obj):
    w(os.path.join(DATA, "sunrise", "item", name + ".json"), obj)


def flat_item_model(name, texture=None, parent="minecraft:item/generated"):
    w(os.path.join(ASSETS, "models", "item", name + ".json"),
      {"parent": parent, "textures": {"layer0": texture or f"{NS}:item/{name}"}})
    w(os.path.join(ASSETS, "items", name + ".json"),
      {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}})


# ---- ItemMachete (ToolAB over ModMaterials.ruggedIron: harvest 2, 350 uses, 6.5 efficiency, 5.2 damage, 10 enchant)
# func_150893_a's speeds as tool rules (first match wins), 0.5 for everything else. setMaxDamage(iron sword 250 + 250).
item("machete", {
    "template": "minecraft:iron_sword",
    "max_stack_size": 1,
    "components": {
        "minecraft:max_damage": 500,
        "minecraft:enchantable": {"value": 10},
        "!minecraft:repairable": {},
        "minecraft:attribute_modifiers": [
            {"type": "minecraft:attack_damage", "amount": 6.2, "id": "minecraft:base_attack_damage",
             "operation": "add_value", "slot": "mainhand"}
        ],
        "minecraft:weapon": {"item_damage_per_attack": 1},
        "minecraft:tool": {
            "default_mining_speed": 0.5,
            "damage_per_block": 1,
            "rules": [
                {"blocks": "minecraft:melon", "speed": 2.0},
                {"blocks": "minecraft:cobweb", "speed": 10.0},
                {"blocks": "#minecraft:leaves", "speed": 15.0},
                {"blocks": f"#{NS}:machete_soft", "speed": 12.0},
                {"blocks": f"#{NS}:machete_wood", "speed": 4.0}
            ]
        }
    }
})
flat_item_model("machete", parent="minecraft:item/handheld")

# Material.plants / vine / coral / gourd / cloth blocks (1.7.10's) in 26.3 names.
w(os.path.join(DATA, "tags", "block", "machete_soft.json"), {"values": [
    "#minecraft:flowers", "#minecraft:saplings", "#minecraft:crops", "#minecraft:wool",
    "minecraft:short_grass", "minecraft:fern", "minecraft:tall_grass", "minecraft:large_fern",
    "minecraft:dead_bush", "minecraft:vine", "minecraft:sugar_cane", "minecraft:lily_pad",
    "minecraft:cocoa", "minecraft:brown_mushroom", "minecraft:red_mushroom", "minecraft:nether_wart",
    "minecraft:attached_melon_stem", "minecraft:attached_pumpkin_stem",
    "minecraft:pumpkin", "minecraft:carved_pumpkin", "minecraft:jack_o_lantern",
    {"id": "#minecraft:corals", "required": False}
]})
# Material.wood: what an axe mines (logs, planks and everything wooden).
w(os.path.join(DATA, "tags", "block", "machete_wood.json"), {"values": ["#minecraft:mineable/axe"]})

# The special renderers draw the Java model centred in the item's block; these place it per context (the 1.7.10
# inventory's block-like view, held pointing forward). First guesses: tune in game.
DISPLAY_3D = {
    "gui": {"rotation": [30, 225, 0], "translation": [0, 0, 0], "scale": [0.625, 0.625, 0.625]},
    "ground": {"rotation": [0, 0, 0], "translation": [0, 3, 0], "scale": [0.5, 0.5, 0.5]},
    "fixed": {"rotation": [0, 90, 0], "translation": [0, 0, 0], "scale": [0.7, 0.7, 0.7]},
    "thirdperson_righthand": {"rotation": [0, 180, 0], "translation": [0, 2, 1], "scale": [0.8, 0.8, 0.8]},
    "thirdperson_lefthand": {"rotation": [0, 180, 0], "translation": [0, 2, 1], "scale": [0.8, 0.8, 0.8]},
    "firstperson_righthand": {"rotation": [0, 180, 0], "translation": [1, 2, 0], "scale": [0.7, 0.7, 0.7]},
    "firstperson_lefthand": {"rotation": [0, 180, 0], "translation": [1, 2, 0], "scale": [0.7, 0.7, 0.7]},
}

# ---- ItemCrossbow (clockworkCrossbow): stack 1, full 3D, drawn by the special renderer
item("clockwork_crossbow", {"template": "minecraft:stick", "max_stack_size": 1})
w(os.path.join(ASSETS, "models", "item", "clockwork_crossbow.json"), {
    "parent": "minecraft:item/generated",
    "textures": {"layer0": f"{NS}:item/clockwork_crossbow"},
    "gui_light": "side",
    # RendererItemClockworkCrossbow's transforms (the special renderer starts from these).
    "display": DISPLAY_3D
})
w(os.path.join(ASSETS, "items", "clockwork_crossbow.json"), {"model": {
    "type": "minecraft:special", "base": f"{NS}:item/clockwork_crossbow",
    "model": {"type": f"{NS}:clockwork_crossbow"}}})

# ---- ArmorAB over ModMaterials.ruggedLeather (durability 15, reduction {2,5,4,2}, enchantability 12); repaired with
# leather. Max damage set by each class.
ARMOR = [
    ("adventure_hat", "head", 2, 100, "minecraft:item.armor.equip_leather"),     # leather helmet 55 + 45
    ("adventure_suit", "chest", 5, 150, "minecraft:item.armor.equip_leather"),   # leather chestplate 80 + 70
    ("adventure_pants", "legs", 4, 150, "minecraft:item.armor.equip_leather"),   # leather leggings 75 + 75
    ("piston_boots", "feet", 2, 250, "minecraft:item.armor.equip_leather"),      # iron boots 195 + 55
]
TEMPLATE = {"head": "minecraft:leather_helmet", "chest": "minecraft:leather_chestplate",
            "legs": "minecraft:leather_leggings", "feet": "minecraft:leather_boots"}
MOD_ID = {"head": "helmet", "chest": "chestplate", "legs": "leggings", "feet": "boots"}
for name, slot, armor, dur, sound in ARMOR:
    mods = [
        {"type": "minecraft:armor", "amount": float(armor), "id": f"minecraft:armor.{MOD_ID[slot]}",
         "operation": "add_value", "slot": slot},
    ]
    if name == "piston_boots":
        # PlayerEventHandler.tickPlayer: stepHeight 1.001 (from 0.5) while worn (pistonBootsAutoStep); onPlayerJump:
        # motionY += pistonBootsJumpHeight / 10 (0.3) on every jump.
        mods.append({"type": "minecraft:step_height", "amount": 0.401, "id": f"{NS}:piston_boots_step",
                     "operation": "add_value", "slot": "feet"})
        mods.append({"type": "minecraft:jump_strength", "amount": 0.3, "id": f"{NS}:piston_boots_jump",
                     "operation": "add_value", "slot": "feet"})
    item(name, {
        "template": TEMPLATE[slot],
        "max_stack_size": 1,
        "components": {
            "minecraft:max_damage": dur,
            "minecraft:enchantable": {"value": 12},
            "minecraft:repairable": {"items": "minecraft:leather"},
            "minecraft:attribute_modifiers": mods,
            "minecraft:equippable": {"slot": slot, "equip_sound": sound, "asset_id": f"{NS}:{name}"}
        }
    })
    if name == "adventure_hat":
        # RendererItemAdventureHat: the item is the 3D hat everywhere.
        w(os.path.join(ASSETS, "models", "item", name + ".json"),
          {"parent": "minecraft:item/generated", "textures": {"layer0": f"{NS}:item/{name}"}, "gui_light": "side",
           "display": DISPLAY_3D})
        w(os.path.join(ASSETS, "items", name + ".json"), {"model": {
            "type": "minecraft:special", "base": f"{NS}:item/{name}",
            "model": {"type": f"{NS}:adventure_hat"}}})
    else:
        flat_item_model(name)
    layer = "humanoid_leggings" if slot == "legs" else "humanoid"
    w(os.path.join(ASSETS, "equipment", name + ".json"), {"layers": {layer: [{"texture": f"{NS}:{name}"}]}})

# ---- ItemComponent: the nine metas as items (stack 16, no repair)
for name in ["sleeping_bag", "backpack_tank", "hose_head", "machete_handle", "copter_engine", "copter_blades",
             "inflatable_boat", "inflatable_boat_motorized", "hydro_blades"]:
    item(name, {"template": "minecraft:paper", "max_stack_size": 16})
    flat_item_model(name)

# ---- BlockCampFire: Material.rock, light 11, bounds 0.2..0.8 x 0..0.15, drawn by its tile renderer (no model),
# its item the flat campFire icon. Hardness: Block default 0 (setHardness never called), so it breaks at once.
w(os.path.join(DATA, "sunrise", "block", "block_camp_fire.json"), {
    "template": "minecraft:stone",
    "properties": {"hardness": 0.0, "explosion_resistance": 0.0, "light": 11, "requires_tool": False,
                   "sounds": "minecraft:stone", "occludes": False, "render_shape": "ENTITYBLOCK_ANIMATED"},
    "shapes": {"default": [[0.2, 0.0, 0.2, 0.8, 0.15, 0.8]]},
    "item": True
})
w(os.path.join(ASSETS, "blockstates", "block_camp_fire.json"),
  {"variants": {"": {"model": f"{NS}:block/block_camp_fire"}}})
w(os.path.join(ASSETS, "models", "block", "block_camp_fire.json"),
  {"textures": {"particle": f"{NS}:block/camp_fire"}, "elements": []})
flat_item_model("block_camp_fire", texture=f"{NS}:block/camp_fire")
# Java's block drops itself (Block.getItemDropped default).
w(os.path.join(DATA, "loot_table", "blocks", "block_camp_fire.json"), {
    "type": "minecraft:block",
    "pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": f"{NS}:block_camp_fire",
                                       "condition": {"type": "minecraft:survives_explosion"}}]}],
    "random_sequence": f"{NS}:blocks/block_camp_fire"
})

# ---- BlockSleepingBag: BlockDirectional over Material.cloth, a two-block bed 0.1 high (bounds 0..1 x 0..0.1), no
# drops (getItemDropped null), no creative item. Template: 26.3's model-drawn straw bed (facing, part, occupied).
# The id ends in "_bed": Sunrise tells beds by that suffix (BlockPropsGame.is_bed).
low = [[0.0, 0.0, 0.0, 1.0, 0.1, 1.0]]
w(os.path.join(DATA, "sunrise", "block", "sleeping_bag_bed.json"), {
    "template": "minecraft:straw_bed",
    "properties": {"hardness": 0.0, "sounds": "minecraft:white_wool", "occludes": False, "render_shape": "MODEL"},
    "shapes": {"default": low},
    "item": False
})
states = {}
for facing, y in [("south", 0), ("west", 90), ("north", 180), ("east", 270)]:
    for part in ["head", "foot"]:
        v = {"model": f"{NS}:block/sleeping_bag_{'head' if part == 'head' else 'feet'}"}
        if y:
            v["y"] = y
        states[f"facing={facing},part={part}"] = v
w(os.path.join(ASSETS, "blockstates", "sleeping_bag_bed.json"), {"variants": states})
# BlockSleepingBag.getIcon (render type 14, RenderBlocks.renderBlockBed): the bottom is oak planks, the top the
# head/feet top icon, the outer end its end icon, the long sides its side icons; 0.1 high (1.6 px). In the south
# variant the head is the south block, its end facing south; the feet's end faces north.
for half, end_face in [("head", "south"), ("feet", "north")]:
    t = f"{NS}:block/sleeping_bag_{half}"
    faces = {
        "down": {"uv": [0, 0, 16, 16], "texture": "#bottom", "cullface": "down"},
        "up": {"uv": [0, 0, 16, 16], "texture": "#top"},
        "east": {"uv": [0, 14.4, 16, 16], "texture": "#side", "cullface": "east"},
        "west": {"uv": [16, 14.4, 0, 16], "texture": "#side", "cullface": "west"},
        end_face: {"uv": [0, 14.4, 16, 16], "texture": "#end", "cullface": end_face},
    }
    w(os.path.join(ASSETS, "models", "block", f"sleeping_bag_{half}.json"), {
        "textures": {"particle": t + "_top", "top": t + "_top", "side": t + "_side", "end": t + "_end",
                     "bottom": "minecraft:block/oak_planks"},
        "elements": [{"from": [0, 0, 0], "to": [16, 1.6, 16], "faces": faces}]
    })

# ---- ModWorldGen (Java defaults: Bat in dungeons and mineshafts, Iron Golem in the blacksmith; Pigman and bonus
# chest off; villager trades off by disableVillagerTrade). Rolls: one chance per chest, from the 1.7.10 weights.
GLM = [
    ("bat_dungeon", "minecraft:chests/simple_dungeon", "bat", 0.13),
    ("bat_mineshaft", "minecraft:chests/abandoned_mineshaft", "bat", 0.40),
    ("iron_golem_blacksmith", "minecraft:chests/village/village_weaponsmith", "iron_golem", 0.11),
]
for path, table, skin, chance in GLM:
    w(os.path.join(DATA, "loot_modifiers", path + ".json"), {
        "type": f"{NS}:backpack_loot",
        "condition": {"type": "neoforge:loot_table_id", "loot_table_id": table},
        "skin": skin,
        "chance": chance
    })
print("ok")

# ItemMachete.onBlockStartBreak (ItemShears'): shearable blocks broken with a machete drop themselves.
w(os.path.join(DATA, "loot_modifiers", "machete_shear.json"), {
    "type": f"{NS}:machete_shear",
    "condition": {"type": "minecraft:match_tool", "predicate": {"items": f"{NS}:machete"}}
})
print("glm ok")
