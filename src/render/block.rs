//! The placed backpack: RendererAdventureBackpackBlock + ModelBackpackBlock. Drawn once and kept (`draw.keep`)
//! until the block entity's data or state changes, so a frame costs nothing.
//!
//! Reads the client's copy of the block entity, as the update tag sends it (worker A's
//! `block_entity_update_tag`): Java's tile layout `wearableData` {`type`, `leftTank`, `rightTank`} and the
//! `sleepingbag` flag; the block state's `facing` is Java's `dir` (the placer's look).

use super::models;
use super::*;
use crate::core::{self as c, BASIC_TANK_CAPACITY};

/// The tile's compound key (`Constants.TAG_WEARABLE_COMPOUND`).
pub(crate) const TAG_WEARABLE_COMPOUND: &str = "wearableData";
/// `TileAdventureBackpack.writeToNBT`: `compound.setBoolean("sleepingbag", sleepingBagDeployed)`.
pub(crate) const TAG_SLEEPING_BAG: &str = "sleepingbag";

/// The block state's `facing` value, as Powah reads a state property.
fn facing(host: &dyn Host, state: BlockState) -> Option<String> {
    let s = host.block_state_string(state)?;
    let props = s.split_once('[')?.1.trim_end_matches(']');
    props.split(',').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == "facing").map(|(_, v)| v.to_owned())
}

/// The degrees about +y for the block's `facing` (worker A's: Java's metadata `dir`, the way the placer looked:
/// south = dir 0). Java turns the flipped model by -180, -90, 0, -270 for dir 0..3, which is 180, 90, 0, -90
/// about the world's y: the pocket (south at 0) faces back at the placer.
fn facing_degrees(facing: Option<&str>) -> f32 {
    match facing {
        Some("south") => 180.0,
        Some("west") => 90.0,
        Some("east") => -90.0,
        _ => 0.0,
    }
}

/// `block_entity_submit` for `adventurebackpack:block_backpack`.
pub(crate) fn submit(host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
    if event.block != c::BLOCK_BACKPACK {
        return;
    }
    let nbt = event.entity.nbt();
    let empty = Compound::new();
    let data = cget_compound(nbt, TAG_WEARABLE_COMPOUND).unwrap_or(&empty);
    let skin = skin_of_meta(tag_int(cget(data, c::TAG_TYPE)) as u8);
    let sleeping_bag = tag_int(cget(nbt, TAG_SLEEPING_BAG)) != 0;
    let left = shown_tank(host, data, c::TAG_LEFT_TANK, BASIC_TANK_CAPACITY);
    let right = shown_tank(host, data, c::TAG_RIGHT_TANK, BASIC_TANK_CAPACITY);
    let turn = facing_degrees(facing(host, event.state).as_deref());
    let draw = &mut *event.draw;
    let parts = models::block_backpack();
    let sprite = skin_sprite(skin);
    let ty = skin_type(skin).id;

    // glTranslatef(x + .5, y + .5, z + .5); glRotatef(180, 0, 0, 1); the facing's turn; model at 1/20 scale.
    draw.push();
    draw.translate([0.5, 0.5, 0.5]);
    if turn != 0.0 {
        draw.rotate_about([0.0, 1.0, 0.0], turn, [0.0; 3]);
    }
    draw.rotate_about([0.0, 0.0, 1.0], 180.0, [0.0; 3]);
    draw.push();
    draw.scale([0.8, 0.8, 0.8]);
    draw.model_part(&parts.main_body, sprite, 0xFF_FFFF);
    draw.model_part(&parts.tank_left, sprite, 0xFF_FFFF);
    draw.model_part(&parts.tank_right, sprite, 0xFF_FFFF);
    if !sleeping_bag {
        draw.model_part(&parts.bed, sprite, 0xFF_FFFF);
    }
    if ty == "pig" || ty == "horse" {
        draw.model_part(&parts.pig_nose, sprite, 0xFF_FFFF);
    }
    if ty == "villager" || ty == "iron_golem" {
        draw.model_part(&parts.villager_nose, sprite, 0xFF_FFFF);
    }
    if ty == "ocelot" {
        draw.model_part(&parts.ocelot_nose, sprite, 0xFF_FFFF);
    }
    draw.pop();
    // ModelBackpackBlock.render: each tank's fluid in a 0.15 x 0.39 x 0.15 box at tankTop's rotation point * 0.1
    // plus (-0.22, 0.05, 0.15) left / (0.48, 0.05, 0.15) right, filled from the bottom (y down here).
    if let Some(t) = &left {
        fluid_cuboid(draw, &t.stack, t.fill, [0.28, 0.43], 0.44, 0.05, [-0.10, 0.05]);
    }
    if let Some(t) = &right {
        fluid_cuboid(draw, &t.stack, t.fill, [-0.42, -0.27], 0.44, 0.05, [-0.10, 0.05]);
    }
    draw.pop();
    draw.keep();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn facing_turns() {
        assert_eq!(facing_degrees(Some("south")), 180.0);
        assert_eq!(facing_degrees(Some("north")), 0.0);
        assert_eq!(facing_degrees(None), 0.0);
    }
}
