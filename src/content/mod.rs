//! Worker E1's content: ItemMachete (data: its tool rules; `worldgen` its shearing), ItemCrossbow (`crossbow`),
//! ArmorAB (`armor`), ItemComponent (data, and the inflatable boats' placing in `boat`), EntityInflatableBoat
//! (`boat`), BlockCampFire (`campfire`), ModWorldGen and the Dragon backpack's egg (`worldgen`). The sleeping bag is
//! `crate::sleeping`. The Java models are `models`, drawn through `model`.

pub(crate) mod armor;
pub(crate) mod boat;
pub(crate) mod campfire;
pub(crate) mod crossbow;
pub(crate) mod model;
pub(crate) mod models;
pub(crate) mod worldgen;

use crate::core::*;
use mod_api::*;

/// The Part on E1's behaving items.
pub(crate) struct ContentItems;

/// The keys of the crossbow, the boots and the two boats, compared by key (no lookups or allocations per tick).
static KEYS: std::sync::OnceLock<[ItemKey; 4]> = std::sync::OnceLock::new();

pub(crate) fn register(r: &mut dyn Registrar) {
    let keys = [CLOCKWORK_CROSSBOW, PISTON_BOOTS, INFLATABLE_BOAT, INFLATABLE_BOAT_MOTORIZED].map(|item| r.item_key(item));
    for key in keys {
        r.item_part(key, ContentItems);
    }
    let _ = KEYS.set(keys);
    campfire::register(r);
    boat::register(r);
    worldgen::register(r);
    armor::register(r);
}

#[mod_api::sunrise_part]
impl ItemPart for ContentItems {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            // The client predicts a use for the crossbow and the boats (the server decides what happens).
            return Some(InteractionResult::Consume);
        };
        let [k_crossbow, _, k_boat, k_motorized] = *KEYS.get()?;
        let item = event.stack.item();
        if item == k_crossbow {
            crossbow::use_item(host, event)
        } else if item == k_boat {
            boat::place(host, event, false)
        } else if item == k_motorized {
            boat::place(host, event, true)
        } else {
            None
        }
    }

    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        let Some([k_crossbow, k_boots, _, _]) = KEYS.get().copied() else { return };
        if event.item == k_crossbow {
            crossbow::inventory_tick(host, event);
        } else if event.item == k_boots {
            armor::boots_tick(host, event);
        }
    }
}

/// `register_special_model_renderer`: the crossbow's and the hat's 3D item models.
pub(crate) fn register_special_models(event: &mut RegisterSpecialModelRendererEvent<'_>) {
    if let Ok(id) = Identifier::parse("adventurebackpack:clockwork_crossbow") {
        event.renderers.register(id, crossbow::special_factory());
    }
    if let Ok(id) = Identifier::parse("adventurebackpack:adventure_hat") {
        event.renderers.register(id, armor::hat_factory());
    }
}

/// `entity_interact` on the server: an inflatable boat is boarded.
pub(crate) fn entity_interact(host: &mut dyn ServerHost, event: &EntityInteractEvent<'_>) -> Option<InteractionResult> {
    (event.kind == ENTITY_INFLATABLE_BOAT).then(|| boat::interact(host, event)).flatten()
}

/// `attack_entity`: an inflatable boat takes the hit itself.
pub(crate) fn attack_entity(host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) {
    if event.kind == ENTITY_INFLATABLE_BOAT {
        boat::attacked(host, event);
    }
}
