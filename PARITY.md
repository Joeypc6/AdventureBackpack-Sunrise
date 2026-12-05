# Parity audit: Adventure Backpack

Audited 2026-12-05. Original: Adventure Backpack 2 (GT: New Horizons, Minecraft 1.7.10). Port: development source for Sunrise Dev 814d486, not released.

**Parity: 7% (13 of 191 rows are Same).**

Same 13, Differs 72, Missing 43, Engine-blocked 0, Untested 63.

Parity is the number of Same rows divided by all rows, rounded to a whole number. A row is Same only with a unit test, an in-game observation or, where noted, a code check. A unit test covers only the logic its row names. Differences found by reading the code are listed even where the feature has not been played. No row is marked Engine-blocked because no Sunrise issue has been filed for these gaps yet.

| Area | Feature | Status | Notes |
|---|---|---|---|
| Item | Adventure backpack item | Untested | Written; no in-game evidence yet. |
| Item | Skin type list and ids (77 skins) | Same | Unit tests: ids are unique and round-trip. |
| Item | Skin looks (item models and textures) | Untested | Written; no in-game evidence yet. |
| Item | Holiday look date table of the Standard skin | Same | Unit test. |
| Item | Item icon shows the tank fluids | Missing | Item models are static and show no fluid. |
| Item | Adventurer's hat (3D worn model) | Untested | Written; no in-game evidence yet. |
| Item | Adventurer's suit | Untested | Written; no in-game evidence yet. |
| Item | Adventurer's pants | Untested | Written; no in-game evidence yet. |
| Item | Rugged leather armour cannot be dyed | Same | Seen in game: the dye recipe gives nothing. |
| Item | Piston boots: step height and jump boost | Untested | Written; no in-game evidence yet. |
| Item | Piston boots: sprint speed boost | Untested | Written; no in-game evidence yet. |
| Item | Piston boots: fall cancel | Untested | Written; no in-game evidence yet. |
| Item | Piston boots: jump sound | Missing | No sound when jumping. |
| Item | Machete: mining speeds | Untested | Written; no in-game evidence yet. |
| Item | Machete: shearing drops | Differs | Done as a loot modifier for a fixed set of plants. |
| Item | Clockwork crossbow: shooting | Differs | Shoots a vanilla arrow; punch has no effect on it. |
| Item | Clockwork crossbow: 3D model and sound | Untested | Written; no in-game evidence yet. |
| Item | Copter pack item | Untested | Written; no in-game evidence yet. |
| Item | Coal jetpack item | Untested | Written; no in-game evidence yet. |
| Item | Hose item | Untested | Written; no in-game evidence yet. |
| Item | Hose names per mode and tank | Same | Unit test. |
| Item | Hose tooltip (keys and dump warning) | Missing | Not written. |
| Item | Melon juice bottle | Untested | Written; no in-game evidence yet. |
| Item | Crafting component items | Untested | Written; no in-game evidence yet. |
| Item | Creative tab | Differs | Lists the backpack once; skin variants are unverified. |
| Block | Placing a backpack and opening its screen with right-click | Same | Seen in game in four runs. |
| Block | Placed backpack keeps contents and drops correctly | Untested | Written; no in-game evidence yet. |
| Block | Sneak-break equips the placed backpack | Untested | Written; no in-game evidence yet. |
| Block | Placed backpack shared by several viewers | Differs | Only one player can have it open at a time. |
| Block | Hoppers and automation into a placed backpack | Missing | Hoppers cannot insert into it. |
| Block | Placed backpack light (glowstone, lava tanks) | Differs | Only lava counts among tank fluids. |
| Block | Redstone backpack block gives redstone power | Untested | Written; no in-game evidence yet. |
| Block | Bookshelf backpack enchanting power | Untested | Written; no in-game evidence yet. |
| Block | Bookshelf backpack enchanting particles | Missing | No particles. |
| Block | Cactus backpack hurts what touches it | Missing | No contact damage. |
| Block | Placed backpack 3D renderer | Untested | Written; no in-game evidence yet. |
| Block | Camp fire block: model, light, particles | Untested | Written; no in-game evidence yet. |
| Block | Sleeping bag: deploy from a placed backpack | Untested | Written; no in-game evidence yet. |
| Block | Sleeping bag: portable use while worn | Differs | Night and monster checks are the mod's own. |
| Block | Sleeping bag: keeps your spawn point | Untested | Written; no in-game evidence yet. |
| GUI | Backpack screen: 48 storage slots and 2 tool slots | Untested | Written; no in-game evidence yet. |
| GUI | Backpack screen: two 4000 mB tanks and bucket slots | Untested | Written; no in-game evidence yet. |
| GUI | Backpack screen: 3x3 crafting grid | Differs | Result-slot clicks are handled by the mod. |
| GUI | Backpack screen: equip, unequip and sleeping bag buttons | Untested | Written; no in-game evidence yet. |
| GUI | Backpack tooltip (contents and tanks) | Untested | Written; no in-game evidence yet. |
| GUI | Rainbow name colours and stored item count | Same | Unit tests. |
| GUI | Copter pack screen | Differs | Shift-click follows the engine's default routing. |
| GUI | Coal jetpack screen | Differs | Shift-click follows the engine's default routing. |
| GUI | Tank and gauge HUD overlay | Differs | Fixed at the default positions. |
| GUI | Potion status overlay and boss-bar indent | Missing | Not ported. |
| GUI | In-game config screen | Missing | There is no config screen. |
| Recipe | Standard backpack recipe | Untested | Written; no in-game evidence yet. |
| Recipe | Skin recipe layouts and matching (71 recipes) | Same | Unit tests parse and match them. |
| Recipe | Skin crafting moves the backpack's items into the result | Untested | Written; no in-game evidence yet. |
| Recipe | Skin recipes shown in the recipe viewer | Missing | The viewer shows no skin recipes; the guide lists them. |
| Recipe | Item, tool, armour and component recipes | Differs | 1.7.10 ingredients mapped to modern vanilla items and tags. |
| Recipe | Saddle recipe | Untested | Written; no in-game evidence yet. |
| Recipe | Dragon egg returned after crafting the Dragon backpack | Untested | Written; no in-game evidence yet. |
| Recipe | Pack-specific recipe set for GregTech New Horizons (dreamcraft) | Missing | Not ported. |
| Mechanic | Wearing the backpack: equip, unequip, sync | Untested | Written; no in-game evidence yet. |
| Mechanic | Worn 3D model on players, with tanks and tools | Untested | Written; no in-game evidence yet. |
| Mechanic | Translucent Quartz, Slime and Snow skins | Differs | Drawn opaque. |
| Mechanic | Invisibility and translucency hide or fade the worn pack | Missing | The pack always draws. |
| Mechanic | Worn pack follows the player's scale attribute | Differs | Drawn at normal size on scaled players. |
| Mechanic | Death: search order for placing the backpack | Same | Unit test of the spiral search. |
| Mechanic | Death placement and keep-inventory behaviour | Untested | Written; no in-game evidence yet. |
| Mechanic | Worn data survives respawn, relog and dimension change | Untested | Written; no in-game evidence yet. |
| Mechanic | Open-inventory and toggle-action keys | Untested | Written; no in-game evidence yet. |
| Mechanic | Tool cycling with Shift and the mouse wheel | Untested | Written; no in-game evidence yet. |
| Mechanic | Skeleton backpack bow cycling | Missing | Not ported. |
| Ability | Sunflower | Untested | Written; no in-game evidence yet. |
| Ability | Bat (night vision toggle) | Differs | Its effects are marked another way than in the original. |
| Ability | Squid | Differs | Its effects are marked another way than in the original. |
| Ability | Pigman | Differs | Its effects are marked another way than in the original. |
| Ability | Dragon | Untested | Written; no in-game evidence yet. |
| Ability | Rainbow | Untested | Written; no in-game evidence yet. |
| Ability | Iron Golem | Untested | Written; no in-game evidence yet. |
| Ability | Cactus (worn) | Differs | Tank filling is saved once a second. |
| Ability | Pig | Untested | Written; no in-game evidence yet. |
| Ability | Chicken | Untested | Written; no in-game evidence yet. |
| Ability | Melon (worn) | Differs | Tank filling is saved once a second. |
| Ability | Creeper | Untested | Written; no in-game evidence yet. |
| Ability | Cow | Differs | Tank filling is saved once a second. |
| Ability | Mooshroom | Differs | Tank filling is saved once a second. |
| Ability | Blaze | Untested | Written; no in-game evidence yet. |
| Ability | Slime: speed, sound and trail | Untested | Written; no in-game evidence yet. |
| Ability | Slime: sliding when standing still | Missing | No slide. |
| Ability | Wolf: wolves stay calm | Untested | Written; no in-game evidence yet. |
| Ability | Ocelot: creepers flee | Differs | No line-of-sight check. |
| Ability | Placed Cactus backpack collects rain | Untested | Written; no in-game evidence yet. |
| Ability | Placed Melon backpack fills over time | Untested | Written; no in-game evidence yet. |
| Ability | Placed Cow backpack makes milk | Untested | Written; no in-game evidence yet. |
| Ability | Effects removed when the backpack comes off | Untested | Written; no in-game evidence yet. |
| Ability | Lightning strike event | Untested | Written; no in-game evidence yet. |
| Ability | Creeper death and Iron Golem fall events | Untested | Written; no in-game evidence yet. |
| Ability | Horses follow a Horse backpack wearer | Differs | Ownership is written straight into the horse's data. |
| Ability | Golden apple with the Rainbow backpack (nyan) | Differs | Sound comes from the server; particles are note particles. |
| Ability | Arrows leaking from a Skeleton backpack | Missing | Not ported. |
| Entity | Rideable spider | Differs | Zombie-sized hitbox, poison not refused, server-side steering, eyes not glowing. |
| Entity | Inflatable boat | Differs | Server-side movement only, so riding is less smooth. |
| Entity | Motorized boat | Differs | No default recipe, and the motor has no effect, as in the original. |
| Fluid | Milk, melon juice and mushroom stew fluids | Untested | Written; no in-game evidence yet. |
| Fluid | Containers for milk, melon juice and mushroom stew | Same | Unit test. |
| Fluid | Which fluids have drink effects, and their durations | Same | Unit test. |
| Fluid | Drink effects applied in game | Untested | Written; no in-game evidence yet. |
| Fluid | Other containers (water bottles, other mods' cells) | Missing | Only buckets and the mod's three containers work. |
| Fluid | Hose suck mode | Untested | Written; no in-game evidence yet. |
| Fluid | Hose spill mode | Untested | Written; no in-game evidence yet. |
| Fluid | Hose drink mode | Untested | Written; no in-game evidence yet. |
| Fluid | Milking cows and mooshrooms with the hose | Untested | Written; no in-game evidence yet. |
| Machine | Copter pack flight, hover and fall damage | Untested | Written; no in-game evidence yet. |
| Machine | Copter and jetpack lift calculation | Same | Unit test. |
| Machine | Copter fuels and fuel use | Differs | The fuel list is fixed. |
| Machine | Jetpack boiler: steam from water, heating and cooling | Same | Unit tests. |
| Machine | Jetpack thrust | Differs | Fall distance is reduced on landing rather than during flight. |
| Machine | Steam fluid from other mods | Differs | Only a fixed list of mod ids is recognised; otherwise water. |
| Machine | Flight sounds and particles | Differs | Vanilla smoke stands in for the original steam particle. |
| Machine | Copter and jetpack worn models | Untested | Written; no in-game evidence yet. |
| World | Bat and Iron Golem backpacks in chest loot | Untested | Written; no in-game evidence yet. |
| World | Pigman and bonus-chest backpacks (off by default) | Missing | Not added. |
| World | Villager and Pigman backpack trades (off by default) | Missing | Not added. |
| Integration | NEI crafting overlay | Missing | No recipe transfer into the backpack grid. |
| Integration | Waila tooltip for placed backpacks | Missing | No Jade tooltip. |
| Integration | Tinkers' Construct maintenance and inventory tab | Missing | Not ported. |
| Integration | Thaumcraft overlay offset and GTNH Dashboard HUD | Missing | Not ported. |
| Integration | GregTech, Hunger Overhaul and other mod helpers | Missing | Not ported. |
| Data | Translations in 10 languages | Untested | Written; no in-game evidence yet. |
| Command | Commands (the original has none) | Same | Neither version adds a command; checked in code. |
| Config | Backpack abilities | Differs | Fixed at the original default; there is no config file. |
| Config | Backpack death placement | Differs | Fixed at the original default; there is no config file. |
| Config | Campfire spawn | Differs | Fixed at the original default; there is no config file. |
| Config | Hose drink mode | Differs | Fixed at the original default; there is no config file. |
| Config | Tools cycling | Differs | Fixed at the original default; there is no config file. |
| Config | Portable sleeping bag | Differs | Fixed at the original default; there is no config file. |
| Config | Back rendering | Differs | Fixed at the original default; there is no config file. |
| Config | Fullness bar | Differs | Fixed at the original default; there is no config file. |
| Config | Tools rendering | Differs | Fixed at the original default; there is no config file. |
| Config | GUI hovering text | Differs | Fixed at the original default; there is no config file. |
| Config | Tank overlay | Differs | Fixed at the original default; there is no config file. |
| Config | Tank overlay stick to right | Differs | Fixed at the original default; there is no config file. |
| Config | Tank overlay stick to bottom | Differs | Fixed at the original default; there is no config file. |
| Config | Tank overlay horizontal indent | Differs | Fixed at the original default; there is no config file. |
| Config | Tank overlay vertical indent | Differs | Fixed at the original default; there is no config file. |
| Config | Copter sound | Differs | Fixed at the original default; there is no config file. |
| Config | Jetpack sound | Differs | Fixed at the original default; there is no config file. |
| Config | Copter fuel list | Differs | Fixed at the original default; there is no config file. |
| Config | Consume dragon egg | Differs | Fixed at the original default; there is no config file. |
| Config | Adventurer set recipes | Differs | Fixed at the original default; there is no config file. |
| Config | Inflatable boat recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Motorized boat recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Crossbow recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Copter pack recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Coal jetpack recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Piston boots recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Saddle recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Machete recipe | Differs | Fixed at the original default; there is no config file. |
| Config | Piston boots auto step | Differs | Fixed at the original default; there is no config file. |
| Config | Piston boots jump height | Differs | Fixed at the original default; there is no config file. |
| Config | Piston boots sprint | Differs | Fixed at the original default; there is no config file. |
| Config | Dragon backpack regeneration | Differs | Fixed at the original default; there is no config file. |
| Config | Dragon backpack damage | Differs | Fixed at the original default; there is no config file. |
| Config | Rainbow speed | Differs | Fixed at the original default; there is no config file. |
| Config | Rainbow sprint speed | Differs | Fixed at the original default; there is no config file. |
| Config | Rainbow jump | Differs | Fixed at the original default; there is no config file. |
| Config | Bat loot | Differs | Fixed at the original default; there is no config file. |
| Config | Bonus chest loot | Differs | Fixed at the original default; there is no config file. |
| Config | Iron Golem loot | Differs | Fixed at the original default; there is no config file. |
| Config | Pigman loot | Differs | Fixed at the original default; there is no config file. |
| Config | Villager trade switch | Differs | Fixed at the original default; there is no config file. |
| Config | Chat messages | Differs | Fixed at the original default; there is no config file. |
| Config | SoulBound enchant | Missing | The option and its behaviour are not ported. |
| Config | Translucency enchant | Missing | The option and its behaviour are not ported. |
| Config | Sticky Items effect | Missing | The option and its behaviour are not ported. |
| Config | Vanilla lead fix | Missing | The option and its behaviour are not ported. |
| Config | Tinkers tool maintenance | Missing | The option and its behaviour are not ported. |
| Config | Tank render type | Missing | The option and its behaviour are not ported. |
| Config | Temperature bar | Missing | The option and its behaviour are not ported. |
| Config | Status overlay | Missing | The option and its behaviour are not ported. |
| Config | Status overlay stick to left | Missing | The option and its behaviour are not ported. |
| Config | Status overlay stick to top | Missing | The option and its behaviour are not ported. |
| Config | Status overlay horizontal indent | Missing | The option and its behaviour are not ported. |
| Config | Status overlay vertical indent | Missing | The option and its behaviour are not ported. |
| Config | Status overlay Thaumcraft offset | Missing | The option and its behaviour are not ported. |
| Config | Piston boots sound | Missing | The option and its behaviour are not ported. |
| Config | Item filters | Missing | The option and its behaviour are not ported. |
| Config | Forbidden dimensions | Missing | The option and its behaviour are not ported. |
| Config | Disallowed items by localised name | Missing | The option and its behaviour are not ported. |
| Config | Disallowed items by internal id | Missing | The option and its behaviour are not ported. |
| Config | Disallowed internal id list | Missing | The option and its behaviour are not ported. |
| Config | Disallowed items by unlocalised name | Missing | The option and its behaviour are not ported. |
| Config | Boss bar indent | Missing | The option and its behaviour are not ported. |
