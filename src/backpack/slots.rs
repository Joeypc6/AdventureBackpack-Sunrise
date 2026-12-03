//! `SlotBackpack`, `SlotTool` and the slot layout of `ContainerBackpack`: which stacks each slot takes, and the
//! menu's slot numbers.

use crate::core::*;
use mod_api::*;

/// The backpack menu's container slots: the 54 of the backpack (Java's slot numbers, 0..48 main, 48/49 tools,
/// 50..54 bucket in/out) and the crafting result (`ContainerBackpack.CRAFT_RESULT`).
pub(crate) const CRAFT_RESULT: usize = INVENTORY_SIZE;
pub(crate) const MENU_SLOTS: usize = INVENTORY_SIZE + 1;
/// The player's slots after them, as the game appends them: the 27 main ones (inventory 9..36), then the hotbar.
pub(crate) const PLAYER_MAIN_START: usize = MENU_SLOTS;
pub(crate) const PLAYER_HOTBAR_START: usize = MENU_SLOTS + 27;
pub(crate) const MENU_END: usize = MENU_SLOTS + 36;

/// `ContainerBackpack.BACK_INV_ROWS/COLUMNS`, `MATRIX_DIMENSION`.
pub(crate) const BACK_ROWS: usize = 6;
pub(crate) const BACK_COLUMNS: usize = 8;
pub(crate) const MATRIX: usize = 3;

/// `findCraftMatrixEmulationIDs`: the backpack slots that are the crafting grid (its bottom right 3x3), row major.
pub(crate) const fn craft_matrix() -> [usize; MATRIX * MATRIX] {
    let mut out = [0; MATRIX * MATRIX];
    let mut row = 0;
    while row < MATRIX {
        let mut col = 0;
        while col < MATRIX {
            let full_row_sum = (BACK_ROWS - (MATRIX - 1) + row) * BACK_COLUMNS;
            let column_shift = (MATRIX - 1) - col;
            out[row * MATRIX + col] = full_row_sum - column_shift - 1;
            col += 1;
        }
        row += 1;
    }
    out
}
pub(crate) const CRAFT_MATRIX: [usize; 9] = craft_matrix();

pub(crate) fn in_craft_matrix(slot: usize) -> bool {
    CRAFT_MATRIX.contains(&slot)
}

/// `backpackInvIDs`: the main slots a shift-click fills, the crafting grid left out.
pub(crate) fn backpack_inv_ids() -> impl Iterator<Item = usize> {
    (0..INVENTORY_MAIN_SIZE).filter(|s| !in_craft_matrix(*s))
}

/// The player's inventory index (`Inventory`, 0..9 the hotbar) of menu slot `slot`, if it is one of the player's.
pub(crate) fn player_index(slot: usize) -> Option<usize> {
    match slot {
        s if (PLAYER_MAIN_START..PLAYER_HOTBAR_START).contains(&s) => Some(s - PLAYER_MAIN_START + 9),
        s if (PLAYER_HOTBAR_START..MENU_END).contains(&s) => Some(s - PLAYER_HOTBAR_START),
        _ => None,
    }
}

/// The menu slot of the player's inventory index `index` (0..36).
pub(crate) fn menu_slot_of_player(index: usize) -> usize {
    if index < 9 { PLAYER_HOTBAR_START + index } else { PLAYER_MAIN_START + index - 9 }
}

/// `mergePlayerInv`'s order: Java's container lists the hotbar first, then the main inventory.
pub(crate) fn player_merge_order() -> impl Iterator<Item = usize> {
    (0..36).map(menu_slot_of_player)
}

/// `SlotBackpack.FORBIDDEN_CLASSES` in 26.3 terms: no backpack goes into a backpack.
pub(crate) fn valid_item(host: &dyn Host, stack: &ItemStack) -> bool {
    stack.item().id(host).is_none_or(|id| id != BACKPACK)
}

const VALID_TOOL_NAMES: [&str; 8] = ["axe", "crowbar", "drill", "grafter", "hammer", "scoop", "shovel", "wrench"];
const INVALID_TOOL_NAMES: [&str; 4] = ["bow", "bucket", "shield", "sword"];
/// Vanilla's `ItemTool`, `ItemHoe`, `ItemShears`, `ItemFishingRod`, `ItemFlintAndSteel` in 26.3, and the machete.
const VANILLA_TOOLS: [&str; 4] = ["minecraft:shears", "minecraft:fishing_rod", "minecraft:flint_and_steel", MACHETE];

/// `SlotTool.isValidTool`: an unstackable tool, by its kind or (for other mods' tools) by its name, as Java
/// reads the unlocalized name. 26.3's ids carry the same words (`minecraft:iron_pickaxe`, `minecraft:iron_hoe`).
pub(crate) fn is_valid_tool(host: &dyn Host, stack: &ItemStack) -> bool {
    let key = stack.item();
    if host.max_stack_size(key).unwrap_or(64) != 1 {
        return false;
    }
    let Some(id) = key.id(host) else { return false };
    tool_id(id)
}

pub(crate) fn tool_id(id: &str) -> bool {
    if VANILLA_TOOLS.contains(&id) {
        return true;
    }
    let path = id.rsplit(':').next().unwrap_or(id);
    // ItemHoe and ItemTool (pickaxes, axes, shovels): vanilla's own names end with their kind.
    if id.starts_with("minecraft:")
        && ["_pickaxe", "_axe", "_shovel", "_hoe"].iter().any(|k| path.ends_with(k))
    {
        return true;
    }
    // "Just for extra compatibility": other mods' tools by name.
    if INVALID_TOOL_NAMES.iter().any(|n| path.contains(n)) {
        return false;
    }
    VALID_TOOL_NAMES.iter().any(|n| path.contains(n)) || path.ends_with("_hoe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_is_the_bottom_right_square() {
        assert_eq!(CRAFT_MATRIX, [29, 30, 31, 37, 38, 39, 45, 46, 47]);
        assert_eq!(backpack_inv_ids().count(), 39);
    }

    #[test]
    fn player_slots_round_trip() {
        for i in 0..36 {
            assert_eq!(player_index(menu_slot_of_player(i)), Some(i));
        }
        assert_eq!(player_index(CRAFT_RESULT), None);
    }

    #[test]
    fn tools() {
        assert!(tool_id("minecraft:iron_pickaxe"));
        assert!(tool_id("minecraft:golden_hoe"));
        assert!(tool_id("minecraft:shears"));
        assert!(tool_id("othermod:steel_hammer"));
        assert!(!tool_id("minecraft:iron_sword"));
        assert!(!tool_id("minecraft:bow"));
        assert!(!tool_id("minecraft:water_bucket"));
        assert!(!tool_id("minecraft:stick"));
    }
}
