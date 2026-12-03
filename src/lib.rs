//! Adventure Backpack 2 (Darkona; GTNewHorizons fork, LGPL-3.0) for Sunrise's mod API, ported 1:1 from the GTNH
//! 1.7.10 source (`deps/adventurebackpack-src`). See PORT-PLAN.md for the module split.
//!
//! Hooks fan out to the modules: each hook below calls every module that needs it. A module adds its call to an
//! existing hook method, or adds the hook method here if it isn't there yet (never two methods of one name).

mod abilities;
mod backpack;
mod content;
mod core;
mod flight;
mod fluids;
mod recipe_ingredients;
mod recipes;
mod render;
mod sleeping;
mod types;
mod wearing;

use mod_api::*;

#[derive(Default)]
pub struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn component_types(&self, _cx: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        event.register(core::COMP_WEARABLE.into());
    }

    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        core::register(r);
        recipes::register(r);
        render::visuals::register(r);
        fluids::register(r);
        abilities::register(r);
        flight::register(r);
        content::register(r);
        backpack::register(r);
    }

    // ---- render (worker B)
    fn register_layer_definitions(&self, _cx: &RegistrationContext, event: &mut RegisterLayerDefinitionsEvent<'_>) {
        render::models::register_layers(event);
    }

    fn register_entity_layers(&self, _cx: &RegistrationContext, event: &mut RegisterEntityLayersEvent<'_>) {
        render::worn::register_layers(event);
    }

    fn register_select_item_model_property(
        &self,
        _cx: &RegistrationContext,
        event: &mut RegisterSelectItemModelPropertyEvent<'_>,
    ) {
        render::items::register_properties(event);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        render::worn::client_tick(&*host);
        abilities::spider::client_tick(host);
        flight::client_tick(host);
        content::boat::send_input(host);
        backpack::client_tick(host);
    }

    // ---- abilities and fluids (worker C)
    fn register_entity_renderers(&self, _cx: &RegistrationContext, event: &mut RegisterEntityRenderersEvent<'_>) {
        event.renderers.register(core::ENTITY_FRIENDLY_SPIDER.to_owned(), std::sync::Arc::new(abilities::spider::RideableSpiderRenderer));
        content::boat::register_renderers(event);
    }

    fn player_input(&self, _host: &mut dyn ServerHost, event: &mut PlayerInputEvent<'_>) {
        abilities::spider::on_player_input(event.player, event.flags);
    }

    fn player_logged_out(&self, _host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        backpack::logged_out(event.player);
        abilities::forget(event.player);
        abilities::spider::forget_player(event.player);
        flight::logged_out(_host, event.player);
    }

    fn living_fall(&self, _context: &dyn LoopContext, event: &mut LivingFallEvent<'_>) -> Flow {
        flight::living_fall(event);
        content::armor::living_fall(event);
        if event.cancelled {
            return Flow::Cancel;
        }
        if abilities::cancel_fall(event.entity, event.kind, event.distance) {
            event.cancelled = true;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn living_travel(&self, _context: &dyn LoopContext, event: &mut LivingTravelEvent<'_>) -> Flow {
        if event.kind == core::ENTITY_FRIENDLY_SPIDER {
            abilities::spider::travel(event.entity, event.input, event.velocity);
        }
        Flow::Continue
    }

    fn entity_tick_pre(&self, host: HostSide, event: &mut EntityTickPreEvent<'_>) -> Flow {
        if event.kind == core::ENTITY_FRIENDLY_SPIDER
            && let HostSide::Server(host) = host
        {
            abilities::spider::tick(host, event.entity);
        }
        Flow::Continue
    }

    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        abilities::on_entity_join(host, event.kind, event.subject);
        Flow::Continue
    }

    fn entity_leave_level(&self, host: HostSide<'_>, event: &mut EntityLeaveLevelEvent<'_>) {
        if matches!(host, HostSide::Server(_)) && event.kind == core::ENTITY_FRIENDLY_SPIDER {
            abilities::spider::on_leave(event.entity);
        }
    }

    fn entity_interact(&self, host: HostSide, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
        match host {
            HostSide::Server(host) => content::entity_interact(host, event)
                .or_else(|| abilities::on_entity_interact(host, event.entity, event.kind, event.stack)),
            HostSide::Client(_) => None,
        }
    }

    fn entity_struck_by_lightning(&self, host: &mut dyn ServerHost, event: &mut EntityStruckByLightningEvent) -> Flow {
        abilities::on_struck_by_lightning(host, event.entity);
        Flow::Continue
    }

    fn living_entity_use_item_finish(&self, host: HostSide, event: &mut LivingEntityUseItemFinishEvent<'_>) {
        fluids::hose::on_use_finish(host, event);
    }

    // ---- flight (worker D)
    fn register_gui_layers(&self, _cx: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        flight::register_gui_layers(event);
    }

    fn player_tick_pre(&self, host: HostSide, event: &mut PlayerTickPreEvent) {
        match host {
            HostSide::Client(host) => flight::client_player_tick(host, event.player),
            HostSide::Server(host) => backpack::player_tick_pre(host, event.player),
        }
    }

    fn movement_input_update(&self, _host: &dyn ClientHost, event: &mut MovementInputUpdateEvent<'_>) {
        flight::movement_input(event);
        content::boat::sample_input(event.input);
    }

    fn player_container_open(&self, host: &mut dyn ServerHost, event: &mut PlayerContainerOpenEvent<'_>) {
        flight::container_opened(host, event);
        backpack::container_opened(host, event);
    }

    // ---- other content and the sleeping bag (worker E1)
    fn register_special_model_renderer(&self, _cx: &RegistrationContext, event: &mut RegisterSpecialModelRendererEvent<'_>) {
        content::register_special_models(event);
    }

    fn register_client_item_extensions(&self, _cx: &RegistrationContext, event: &mut RegisterClientItemExtensionsEvent<'_>) {
        content::armor::register_client_item_extensions(event);
    }

    fn attack_entity(&self, host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        content::attack_entity(host, event);
        if event.cancelled { Flow::Cancel } else { Flow::Continue }
    }

    fn item_crafted(&self, host: &mut dyn ServerHost, event: &mut ItemCraftedEvent<'_>) {
        content::worldgen::item_crafted(host, event);
    }

    fn server_tick(&self, _host: &mut dyn ServerHost, _event: &mut ServerTickEvent<'_>) {
        content::armor::server_tick();
    }

    fn player_set_spawn(&self, host: &mut dyn ServerHost, event: &mut PlayerSetSpawnEvent<'_>) -> Flow {
        sleeping::player_set_spawn(host, event);
        Flow::Continue
    }

    fn player_bed_leave(&self, host: &mut dyn ServerHost, event: &mut PlayerBedLeaveEvent<'_>) {
        sleeping::player_bed_leave(host, event);
    }

    fn player_tick_post(&self, host: HostSide, event: &mut PlayerTickPostEvent) {
        if let HostSide::Server(host) = host {
            sleeping::player_tick_post(host, event.player);
            backpack::player_tick_post(host, event.player);
        }
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if event.kind == "minecraft:player"
            && let Some(uuid) = host.entity(event.entity).and_then(|e| e.uuid(host))
        {
            sleeping::player_died(host, uuid);
        }
        backpack::living_death(host, event);
        Flow::Continue
    }

    // ---- backpack (worker A)
    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
        backpack::living_drops(host, event);
        Flow::Continue
    }

    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        backpack::mouse_scrolling(host, event)
    }

    fn build_creative_mode_tab_contents(&self, host: HostSide, event: &mut BuildCreativeModeTabContentsEvent<'_>) {
        match host {
            HostSide::Server(h) => backpack::creative_tab(&*h, event),
            HostSide::Client(h) => backpack::creative_tab(&*h, event),
        }
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        backpack::resync(host, event.player);
    }

    fn player_respawned(&self, host: &mut dyn ServerHost, event: &mut PlayerRespawnedEvent<'_>) {
        backpack::resync(host, event.player);
    }

    fn player_changed_dimension(&self, host: &mut dyn ServerHost, event: &mut PlayerChangedDimensionEvent<'_>) {
        backpack::resync(host, event.player);
    }
}

/// The render worker's block entity hooks need the block side too (attached to the backpack's block entity type by
/// `backpack::register`).
#[mod_api::sunrise_part]
impl BlockPart for Mod {}

#[mod_api::sunrise_part]
impl BlockEntityPart for Mod {
    // ---- render (worker B): the placed backpack. Worker A adds the block entity's other hooks here.
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        render::block::submit(host, event);
    }
}
