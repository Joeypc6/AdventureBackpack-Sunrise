//! `ContainerBackpack` / `ContainerAdventure` and `GuiHandler`'s backpack cases: the backpack's menu, opened on a
//! placed backpack (`Source.TILE`), the one in the main hand (`HOLDING`) or the worn one (`WEARING`).
//!
//! The menu is a blockless mod menu that owns its 55 slots (`owned_slots`): the backpack's 54 in Java's numbering
//! and the crafting result. They are filled from the backpack's data when the menu opens and written back to the
//! backpack after every change (`InventoryBackpack.markDirty`), so the backpack never differs from what the menu
//! shows: a death, a dropped item or a crash in between loses or duplicates nothing. The server alone decides:
//! shift-clicks and the crafting result are answered in `menu_clicked`, so the client never predicts a move the
//! server wouldn't make. One menu type per source tells both sides where the backpack is (the hotbar slot of a held
//! one is locked, as Java's `ContainerAdventure.slotClick` refuses it).

use super::data::Pack;
use super::fluids;
use super::slots::*;
use crate::core::*;
use mod_api::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

pub(crate) const MENU_HOLDING: &str = "adventurebackpack:backpack_holding";
pub(crate) const MENU_WEARING: &str = "adventurebackpack:backpack_wearing";
pub(crate) const MENU_TILE: &str = "adventurebackpack:backpack_tile";
pub(crate) const MENUS: [&str; 3] = [MENU_HOLDING, MENU_WEARING, MENU_TILE];

/// `Constants.Source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Tile,
    Holding,
    Wearing,
}

impl Source {
    pub fn menu(self) -> &'static str {
        match self {
            Source::Tile => MENU_TILE,
            Source::Holding => MENU_HOLDING,
            Source::Wearing => MENU_WEARING,
        }
    }
    pub fn of_menu(menu: &str) -> Option<Self> {
        match menu {
            MENU_TILE => Some(Source::Tile),
            MENU_HOLDING => Some(Source::Holding),
            MENU_WEARING => Some(Source::Wearing),
            _ => None,
        }
    }
}

/// The menu's buttons (`menu_button` ids): GuiAdvBackpack's equip, unequip and sleeping bag buttons, and
/// PlayerActionPacket's GUI_HOLDING_SPACE / GUI_NOT_HOLDING_SPACE.
pub(crate) const BUTTON_EQUIP: i32 = 1;
pub(crate) const BUTTON_UNEQUIP: i32 = 2;
pub(crate) const BUTTON_BED: i32 = 3;
pub(crate) const BUTTON_SPACE_DOWN: i32 = 4;
pub(crate) const BUTTON_SPACE_UP: i32 = 5;

// ---- The tanks in the menu's data: each tank's amount, then each fluid id as 64 bytes in 16 ints.

pub(crate) const D_LEFT_AMOUNT: usize = 0;
pub(crate) const D_RIGHT_AMOUNT: usize = 1;
pub(crate) const D_LEFT_NAME: usize = 2;
pub(crate) const D_RIGHT_NAME: usize = 18;
const NAME_INTS: usize = 16;
pub(crate) const DATA_SLOTS: usize = 34;

fn encode_name(name: &str, out: &mut [i32]) {
    let bytes = name.as_bytes();
    for (i, cell) in out.iter_mut().enumerate() {
        let mut word = [0u8; 4];
        for (k, b) in word.iter_mut().enumerate() {
            *b = bytes.get(i * 4 + k).copied().unwrap_or(0);
        }
        *cell = i32::from_le_bytes(word);
    }
}

pub(crate) fn decode_name(data: &[i32], at: usize) -> String {
    let mut bytes = Vec::with_capacity(NAME_INTS * 4);
    for i in 0..NAME_INTS {
        let w = data.get(at + i).copied().unwrap_or(0).to_le_bytes();
        bytes.extend_from_slice(&w);
    }
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub(crate) fn encode_tanks(left: &Tank, right: &Tank) -> Vec<i32> {
    let mut d = vec![0; DATA_SLOTS];
    let amount = |t: &Tank| if t.is_empty() { 0 } else { t.amount };
    d[D_LEFT_AMOUNT] = amount(left);
    d[D_RIGHT_AMOUNT] = amount(right);
    if !left.is_empty() {
        encode_name(&left.fluid, &mut d[D_LEFT_NAME..D_LEFT_NAME + NAME_INTS]);
    }
    if !right.is_empty() {
        encode_name(&right.fluid, &mut d[D_RIGHT_NAME..D_RIGHT_NAME + NAME_INTS]);
    }
    d
}

// ---- Sessions: whose backpack menu is open, and where its backpack is.

#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub source: Source,
    pub window: i32,
    /// The hotbar slot of a held backpack.
    pub hotbar: usize,
    /// A placed backpack's dimension and position.
    pub tile: Option<(String, [i32; 3])>,
    /// GUI_HOLDING_SPACE: shift-clicked fluid containers go to the inventory instead of the bucket slots.
    pub holding_space: bool,
    /// The tank data last sent.
    pub sent: Vec<i32>,
    pub age: u32,
}

static SESSIONS: Mutex<Option<HashMap<u128, Session>>> = Mutex::new(None);
/// Opens asked for and not yet installed (`player_container_open` makes them sessions).
static PENDING: Mutex<Option<HashMap<u128, Session>>> = Mutex::new(None);

fn with_sessions<R>(f: impl FnOnce(&mut HashMap<u128, Session>) -> R) -> R {
    let mut g = SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

pub(crate) fn session(player: u128) -> Option<Session> {
    with_sessions(|s| s.get(&player).cloned())
}

/// Forget `player`'s session: the menu, if still open, writes nothing back any more.
pub(crate) fn end_session(player: u128) -> Option<Session> {
    with_sessions(|s| s.remove(&player))
}

thread_local! {
    /// Set while the server fills or rewrites the menu's own slots: the slot rules let those writes in.
    static FILLING: Cell<bool> = const { Cell::new(false) };
}

fn filling<R>(f: impl FnOnce() -> R) -> R {
    FILLING.with(|c| c.set(true));
    let r = f();
    FILLING.with(|c| c.set(false));
    r
}

fn menu_key(host: &dyn Host, id: &str) -> Option<MenuKey> {
    host.menu_keys().into_iter().find(|k| k.id(host).is_some_and(|n| n == id))
}

// ---- Where the backpack is: read and write its data.

/// The backpack data a session's menu shows, as it is now.
pub(crate) fn load_target(host: &mut dyn ServerHost, player: u128, s: &Session) -> Option<Compound> {
    match s.source {
        Source::Holding => {
            let place = ItemPlace::PlayerSlot { player, slot: s.hotbar as i32 };
            let stack = place.with_stack(host, |v| v.project()).flatten()?;
            if stack.item().id(&*host) != Some(BACKPACK) {
                return None;
            }
            Some(super::data::data_of(&stack))
        }
        Source::Wearing => {
            let nbt = crate::wearing::worn_nbt(host, player);
            if crate::wearing::worn_id_of(&nbt) != BACKPACK {
                return None;
            }
            Some(crate::wearing::wearable_data_of(&nbt))
        }
        Source::Tile => {
            let (dim, pos) = s.tile.as_ref()?;
            super::block::tile_data(host, dim, *pos)
        }
    }
}

/// Writes `data` to where the session's backpack is. False when it isn't there any more.
pub(crate) fn store_target(host: &mut dyn ServerHost, player: u128, s: &Session, data: Compound) -> bool {
    match s.source {
        Source::Holding => {
            let place = ItemPlace::PlayerSlot { player, slot: s.hotbar as i32 };
            let is_pack = place.with_stack(host, |v| v.item()).is_some_and(|k| k.id(&*host) == Some(BACKPACK));
            if !is_pack {
                return false;
            }
            host.transaction(|host, tx| {
                place
                    .edit(host, tx, |editor| {
                        let _ = editor.set(&WearableData, data);
                    })
                    .map_err(|_| ())
            })
            .is_ok()
        }
        Source::Wearing => {
            let Some(mut stack) = crate::wearing::worn(host, player) else { return false };
            if stack.item().id(&*host) != Some(BACKPACK) {
                return false;
            }
            if stack.set(&WearableData, data).is_err() {
                return false;
            }
            crate::wearing::set_worn(host, player, Some(&stack))
        }
        Source::Tile => {
            let Some((dim, pos)) = s.tile.clone() else { return false };
            super::block::set_tile_data(host, &dim, pos, data)
        }
    }
}

// ---- Opening (GuiHandler.getServerGuiElement)

/// Opens the backpack menu of `source` for `player`, if the backpack is there (GUIPacket's checks).
pub(crate) fn open(host: &mut dyn ServerHost, player: u128, source: Source, tile: Option<(String, [i32; 3])>) -> bool {
    let Some(p) = host.player(player) else { return false };
    if p.is_spectator(&*host).unwrap_or(false) {
        return false;
    }
    let hotbar = p.selected_slot(&*host).unwrap_or(0);
    if source == Source::Tile {
        let Some((_, pos)) = &tile else { return false };
        // One player at a time looks into a placed backpack: the menu holds a copy of its slots.
        let dim = tile.as_ref().map(|(d, _)| d.clone()).unwrap_or_default();
        let taken = with_sessions(|s| {
            s.iter().any(|(who, x)| *who != player && x.tile.as_ref().is_some_and(|(d, at)| at == pos && *d == dim))
        });
        if taken {
            return false;
        }
    }
    let mut s = Session { source, window: 0, hotbar, tile, holding_space: false, sent: Vec::new(), age: 0 };
    let Some(data) = load_target(host, player, &s) else { return false };
    let pack = Pack::load_settings(&data);
    let Some(menu) = menu_key(&*host, source.menu()) else { return false };
    let mut request = ModMenuOpen::new(menu, Text::translate("item.adventurebackpack.adventure_backpack", Vec::new()));
    request.data = encode_tanks(&pack.left, &pack.right);
    s.sent = request.data.clone();
    if let Some((_, pos)) = &s.tile {
        request.pos = Some(*pos);
    }
    if source == Source::Holding {
        request.opening_hand = Some(Hand::Main);
    }
    // The menu open closes the one before: its session ends first, so it writes back what it showed.
    if let Some(old) = session(player) {
        close_now(host, player, &old);
    }
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(player, s);
    match p.open_mod_menu(host, request) {
        Ok(Some(_)) => true,
        _ => {
            PENDING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).remove(&player);
            false
        }
    }
}

/// `player_container_open` for a backpack menu: the session starts and the menu's slots fill from the backpack.
pub(crate) fn opened(host: &mut dyn ServerHost, player: u128, menu_type: &str, menu: MenuRef) {
    let Some(source) = Source::of_menu(menu_type) else { return };
    let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).remove(&player);
    let Some(mut s) = pending.filter(|s| s.source == source) else {
        // Not opened by us (or the request went stale): show nothing rather than a stale copy.
        let _ = menu.close_container(host);
        return;
    };
    s.window = menu.container_id(&*host).unwrap_or(0);
    let Some(data) = load_target(host, player, &s) else {
        let _ = menu.close_container(host);
        return;
    };
    let pack = Pack::load(&*host, &data);
    with_sessions(|m| m.insert(player, s));
    let _ = host.transaction(|host, tx| {
        filling(|| {
            for (slot, stack) in pack.slots.iter().enumerate() {
                if let Some(stack) = stack {
                    let place = ItemPlace::MenuSlot { menu, slot };
                    let _ = place.insert(host, tx, &ItemResource::of(stack), stack.count());
                }
            }
        });
        Ok::<(), ()>(())
    });
}

/// Closes `player`'s backpack menu now; its session's last write already holds what it showed.
pub(crate) fn close_now(host: &mut dyn ServerHost, player: u128, s: &Session) {
    let Some(menu) = host.player(player).and_then(|p| p.container_menu(&*host)) else { return };
    if menu.container_id(&*host) == Some(s.window) && menu.kind(&*host).flatten().as_deref() == Some(s.source.menu()) {
        let _ = menu.close_container(host);
    }
    end_session(player);
}

/// Closes every menu open on the placed backpack at `pos` without writing back (it is being picked up or broken:
/// the backpack's data already holds what those menus showed).
pub(crate) fn close_tile_viewers(host: &mut dyn ServerHost, pos: [i32; 3]) {
    let viewers: Vec<(u128, Session)> = with_sessions(|m| {
        m.iter().filter(|(_, s)| s.tile.as_ref().is_some_and(|(_, at)| *at == pos)).map(|(k, v)| (*k, v.clone())).collect()
    });
    for (player, s) in viewers {
        end_session(player);
        if let Some(menu) = host.player(player).and_then(|p| p.container_menu(&*host))
            && menu.container_id(&*host) == Some(s.window)
        {
            let _ = menu.close_container(host);
        }
    }
}

/// Closes `player`'s backpack menu, writing back, before the backpack moves (equip, unequip, death placement).
pub(crate) fn close_for(host: &mut dyn ServerHost, player: u128) {
    if let Some(s) = session(player) {
        // The menu's removal writes back and drops the bucket slots, as Java's onContainerClosed.
        let Some(menu) = host.player(player).and_then(|p| p.container_menu(&*host)) else {
            end_session(player);
            return;
        };
        if menu.container_id(&*host) == Some(s.window) {
            let _ = menu.close_container(host);
        }
        end_session(player);
    }
}

// ---- Slot rules (SlotBackpack, SlotTool, SlotFluid, SlotCraftResult, the locked held backpack)

pub(crate) fn slot_rules(host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
    let Some(source) = Source::of_menu(event.menu) else { return };
    if FILLING.with(Cell::get) {
        return;
    }
    match event.container {
        MenuContainer::Main => match event.slot {
            s if s < INVENTORY_MAIN_SIZE => event.may_place &= valid_item(host, event.stack),
            TOOL_UPPER | TOOL_LOWER => event.may_place &= is_valid_tool(host, event.stack),
            s if (BUCKET_IN_LEFT..=BUCKET_OUT_RIGHT).contains(&s) => {
                event.may_place &= fluids::fluid_slot_takes(host, event.stack);
                event.max_stack = event.max_stack.min(fluids::FLUID_SLOT_LIMIT);
            }
            CRAFT_RESULT => event.may_place = false,
            _ => {}
        },
        MenuContainer::Player if source == Source::Holding => {
            // ContainerAdventure.slotClick: the held backpack stays where it is.
            let selected = event.context.player.and_then(|u| host.player(u)).and_then(|p| p.selected_slot(host));
            if selected == Some(event.slot) {
                event.may_place = false;
                event.may_pickup = false;
            }
        }
        _ => {}
    }
}

/// `canMergeSlot`: the crafting result is never gathered by a double click.
pub(crate) fn pick_all(event: &mut MenuPickAllEvent<'_>) {
    if Source::of_menu(event.menu).is_some() && event.container == MenuContainer::Main && event.slot == CRAFT_RESULT {
        event.allowed = false;
    }
}

// ---- Writing back (InventoryBackpack.markDirty / dirtyInventory / updateTankSlots) and the crafting result

/// What the menu shows in its 54 backpack slots (`event.context` of a slot change).
fn context_slots(ctx: &MenuSlotContext<'_>) -> Vec<Option<ItemStack>> {
    (0..INVENTORY_SIZE).map(|i| ctx.slot(MenuContainer::Main, i)).collect()
}

fn grid_of(slots: &[Option<ItemStack>]) -> Vec<Option<ItemStack>> {
    CRAFT_MATRIX.iter().map(|&i| slots.get(i).cloned().flatten()).collect()
}

/// `CraftingManager.findMatchingRecipe` on the backpack's grid, for `player`'s level.
fn craft_match(host: &dyn Host, player: u128, grid: Vec<Option<ItemStack>>) -> Option<RecipeMatch> {
    if grid.iter().all(Option::is_none) {
        return None;
    }
    let level = host.player(player)?.level(host)?;
    let kind = Identifier::parse("minecraft:crafting").ok()?;
    let input = RecipeInput::Crafting { width: MATRIX as u32, height: MATRIX as u32, slots: grid };
    level.recipe_for(host, &kind, &input).ok().flatten()
}

/// `menu_slot_changed`: the backpack takes what the menu shows; the bucket slots move fluid; the result follows
/// the grid.
pub(crate) fn slot_changed(host: &mut dyn ServerHost, event: &mut MenuSlotChangedEvent<'_>) {
    let Some(source) = Source::of_menu(event.menu) else { return };
    let Some(player) = event.context.player else { return };
    let Some(s) = session(player).filter(|s| s.source == source) else { return };
    let mut slots = context_slots(event.context);
    let shown_result = event.context.slot(MenuContainer::Main, CRAFT_RESULT);
    let before: Vec<Option<ItemStack>> = slots[BUCKET_IN_LEFT..=BUCKET_OUT_RIGHT].to_vec();
    if let Some(data) = load_target(host, player, &s) {
        let mut pack = Pack::load_settings(&data);
        pack.slots = std::mem::take(&mut slots);
        fluids::update_tank_slots(&*host, &mut pack.slots, &mut pack.left, &mut pack.right);
        for (k, i) in (BUCKET_IN_LEFT..=BUCKET_OUT_RIGHT).enumerate() {
            if pack.slots[i] != before[k] {
                event.outputs.push(MenuSlotWrite::new(MenuContainer::Main, i, pack.slots[i].clone()));
            }
        }
        let tanks = encode_tanks(&pack.left, &pack.right);
        let saved = pack.save(&*host);
        if store_target(host, player, &s, saved) {
            send_tanks(host, player, tanks);
        }
        slots = pack.slots;
    }
    let result = craft_match(&*host, player, grid_of(&slots)).map(|m| m.output);
    if result != shown_result {
        event.outputs.push(MenuSlotWrite::new(MenuContainer::Main, CRAFT_RESULT, result));
    }
}

/// Sends the tanks to the open menu when they changed.
pub(crate) fn send_tanks(host: &mut dyn ServerHost, player: u128, tanks: Vec<i32>) {
    let Some(s) = session(player) else { return };
    if s.sent == tanks {
        return;
    }
    let Some(menu) = host.player(player).and_then(|p| p.container_menu(&*host)) else { return };
    if menu.container_id(&*host) != Some(s.window) {
        return;
    }
    for (i, v) in tanks.iter().enumerate() {
        if s.sent.get(i) != Some(v) {
            let _ = menu.set_data_slot(host, i, *v);
        }
    }
    with_sessions(|m| {
        if let Some(x) = m.get_mut(&player) {
            x.sent = tanks;
        }
    });
}

/// `menu_removed`: the last write-back, and ContainerAdventure.dropContentOnClose: what the bucket slots hold is
/// dropped at the player; the crafting result is not kept.
pub(crate) fn removed(host: &mut dyn ServerHost, event: &mut MenuRemovedEvent<'_>) {
    let Some(source) = Source::of_menu(event.menu) else { return };
    let player = event.uuid;
    let Some(s) = session(player).filter(|s| s.source == source && s.window == event.window) else { return };
    end_session(player);
    let Some(data) = load_target(host, player, &s) else { return };
    let mut pack = Pack::load_settings(&data);
    pack.slots = (0..INVENTORY_SIZE).map(|i| event.owned_slots.get(i).cloned().flatten()).collect();
    fluids::update_tank_slots(&*host, &mut pack.slots, &mut pack.left, &mut pack.right);
    let dropped: Vec<ItemStack> = (BUCKET_IN_LEFT..=BUCKET_OUT_RIGHT).filter_map(|i| pack.slots[i].take()).collect();
    let saved = pack.save(&*host);
    if !store_target(host, player, &s, saved) {
        return;
    }
    if let Some(p) = event.player.or_else(|| host.player(player)) {
        for stack in dropped {
            let _ = p.drop_stack(host, stack, false);
        }
    }
}

// ---- Clicks (ContainerAdventure.slotClick / transferStackInSlot, ContainerBackpack.transferStackToPack, the
// crafting result's SlotCrafting)

const PICKUP: i32 = 0;
const QUICK_MOVE: i32 = 1;
const SWAP: i32 = 2;
const THROW: i32 = 4;

fn live_menu(host: &dyn Host, player: u128, window: i32) -> Option<MenuRef> {
    let menu = host.player(player)?.container_menu(host)?;
    (menu.container_id(host) == Some(window)).then_some(menu)
}

fn at(host: &dyn Host, menu: MenuRef, slot: usize) -> Option<ItemStack> {
    menu.slot(host, slot).flatten()
}

/// `menu_clicked`: the server's own answer to shift-clicks and to the crafting result; the held backpack's
/// slot refuses every click.
pub(crate) fn clicked(host: &mut dyn ServerHost, event: &mut MenuClickedEvent<'_>) -> Flow {
    let Some(source) = Source::of_menu(event.menu) else { return Flow::Continue };
    let player = event.uuid;
    let Some(s) = session(player).filter(|s| s.source == source && s.window == event.window) else {
        return Flow::Continue;
    };
    let Some(menu) = live_menu(&*host, player, event.window) else { return Flow::Continue };
    if event.slot < 0 {
        return Flow::Continue;
    }
    let slot = event.slot as usize;
    if source == Source::Holding {
        let locked = menu_slot_of_player(s.hotbar);
        if slot == locked || (event.mode == SWAP && event.button as usize == s.hotbar) {
            return Flow::Cancel;
        }
    }
    if slot == CRAFT_RESULT {
        match event.mode {
            PICKUP => take_result_to_cursor(host, player, menu),
            QUICK_MOVE => shift_result(host, player, menu),
            SWAP if (0..9).contains(&event.button) => take_result_to_hotbar(host, player, menu, event.button as usize),
            THROW => throw_result(host, player, menu),
            _ => {}
        }
        return Flow::Cancel;
    }
    if event.mode == QUICK_MOVE {
        quick_move(host, player, menu, &s, slot);
        return Flow::Cancel;
    }
    Flow::Continue
}

/// `mergeItemStack` over `targets`: first onto stacks of the same item, then into the first empty slot. How many
/// went. A bucket slot takes a stack whole or not at all (ContainerAdventure.tryMergeItemsInSlot).
fn merge(host: &mut dyn ServerHost, tx: &TransactionContext, menu: MenuRef, stack: &ItemStack, targets: &[usize]) -> u32 {
    let res = ItemResource::of(stack);
    let mut left = stack.count();
    let stackable = host.max_stack_size(stack.item()).unwrap_or(64) > 1;
    if stackable {
        for &t in targets {
            if left == 0 {
                break;
            }
            let Some(there) = at(&*host, menu, t) else { continue };
            if !there.is_stackable_with(stack) {
                continue;
            }
            if (BUCKET_IN_LEFT..=BUCKET_OUT_RIGHT).contains(&t) {
                let room = fluids::FLUID_SLOT_LIMIT.saturating_sub(there.count());
                if left > room {
                    continue;
                }
            }
            left -= ItemPlace::MenuSlot { menu, slot: t }.insert(host, tx, &res, left).unwrap_or(0).min(left);
        }
    }
    if left > 0 {
        for &t in targets {
            if at(&*host, menu, t).is_none() {
                left -= ItemPlace::MenuSlot { menu, slot: t }.insert(host, tx, &res, left).unwrap_or(0).min(left);
                break;
            }
        }
    }
    stack.count() - left
}

/// Moves what `merge` places out of `from`, all in one transaction.
fn move_out(host: &mut dyn ServerHost, menu: MenuRef, from: usize, plan: &dyn Fn(&mut dyn ServerHost, &TransactionContext, &ItemStack) -> u32) {
    let Some(stack) = at(&*host, menu, from) else { return };
    let _ = host.transaction(|host, tx| {
        let moved = plan(host, tx, &stack);
        if moved == 0 {
            return Ok(());
        }
        let took = ItemPlace::MenuSlot { menu, slot: from }.extract(host, tx, &ItemResource::of(&stack), moved).unwrap_or(0);
        if took == moved { Ok(()) } else { Err(()) }
    });
}

fn player_targets() -> Vec<usize> {
    player_merge_order().collect()
}

/// `ContainerBackpack.transferFromSlot` / `transferStackToPack`.
fn quick_move(host: &mut dyn ServerHost, player: u128, menu: MenuRef, s: &Session, from: usize) {
    let Some(stack) = at(&*host, menu, from) else { return };
    // The held backpack's own slot gives nothing (slotClick refuses it before here); nothing moves out of a slot
    // that refuses pickup.
    if menu.slot_gives(&*host, from) == Some(false) {
        return;
    }
    let pack_ids: Vec<usize> = backpack_inv_ids().collect();
    if player_index(from).is_some() {
        // From the player's inventory into the backpack.
        let h = &*host;
        if is_valid_tool(h, &stack) {
            let to_pack = valid_item(h, &stack);
            move_out(host, menu, from, &|host, tx, st| {
                let moved = merge(host, tx, menu, st, &[TOOL_UPPER, TOOL_LOWER]);
                if moved == 0 && to_pack { merge(host, tx, menu, st, &pack_ids) } else { moved }
            });
        } else if fluids::is_container(h, &stack) && !s.holding_space {
            if let Some(target) = fluid_target(host, player, s, menu, &stack, &pack_ids) {
                move_out(host, menu, from, &|host, tx, st| merge(host, tx, menu, st, &target));
            }
        } else if valid_item(h, &stack) {
            move_out(host, menu, from, &|host, tx, st| merge(host, tx, menu, st, &pack_ids));
        }
    } else if in_craft_matrix(from) {
        // transferToPackThenPlayerInv
        let players = player_targets();
        move_out(host, menu, from, &|host, tx, st| {
            let first = merge(host, tx, menu, st, &pack_ids);
            if first < st.count() {
                let Some(rest) = st.clone().shrink(first) else { return first };
                first + merge(host, tx, menu, &rest, &players)
            } else {
                first
            }
        });
    } else {
        let players = player_targets();
        move_out(host, menu, from, &|host, tx, st| merge(host, tx, menu, st, &players));
    }
}

/// `ContainerBackpack.transferFluidContainer`: which slots a shift-clicked fluid container goes to.
fn fluid_target(
    host: &mut dyn ServerHost,
    player: u128,
    s: &Session,
    menu: MenuRef,
    container: &ItemStack,
    pack_ids: &[usize],
) -> Option<Vec<usize>> {
    let data = load_target(host, player, s)?;
    let pack = Pack::load_settings(&data);
    let h = &*host;
    let left_out = at(h, menu, BUCKET_OUT_LEFT);
    let right_out = at(h, menu, BUCKET_OUT_RIGHT);
    let kind = fluids::classify(h, container);
    let left_empty = pack.left.is_empty();
    let right_empty = pack.right.is_empty();
    let fits_left = fluids::equal_and_fits(&kind, &pack.left);
    let fits_right = fluids::equal_and_fits(&kind, &pack.right);
    let same_left = fluids::same_type(h, container, left_out.as_ref());
    let same_right = fluids::same_type(h, container, right_out.as_ref());
    let left = vec![BUCKET_IN_LEFT];
    let right = vec![BUCKET_IN_RIGHT];
    let to_pack = (left_out.is_none() && right_out.is_none() && valid_item(h, container)).then(|| pack_ids.to_vec());
    match kind {
        fluids::Container::Filled { .. } => {
            if left_empty {
                if !right_empty && fits_right && (right_out.is_none() || same_right) {
                    Some(right)
                } else if left_out.is_none() || same_left {
                    Some(left)
                } else {
                    None
                }
            } else if fits_left && (left_out.is_none() || same_left) {
                Some(left)
            } else if (right_empty || fits_right) && (right_out.is_none() || same_right) {
                Some(right)
            } else {
                to_pack
            }
        }
        fluids::Container::Empty => {
            if left_empty {
                if !right_empty && (right_out.is_none() || same_right) { Some(right) } else { to_pack }
            } else if left_out.is_none() || same_left {
                Some(left)
            } else {
                None
            }
        }
        fluids::Container::No => None,
    }
}

/// `SlotCrafting.onPickupFromSlot`: one craft's inputs used up, their remainders left in the grid (or given to the
/// player where the slot isn't empty), and the next result put in place. The crafted stack, or None.
fn craft_once(host: &mut dyn ServerHost, tx: &TransactionContext, player: u128, menu: MenuRef) -> Option<ItemStack> {
    let grid: Vec<Option<ItemStack>> = CRAFT_MATRIX.iter().map(|&i| at(&*host, menu, i)).collect();
    let m = craft_match(&*host, player, grid.clone())?;
    let shown = at(&*host, menu, CRAFT_RESULT)?;
    if shown != m.output {
        return None;
    }
    for (k, &slot) in CRAFT_MATRIX.iter().enumerate() {
        let Some(input) = &grid[k] else { continue };
        let place = ItemPlace::MenuSlot { menu, slot };
        if place.extract(host, tx, &ItemResource::of(input), 1).unwrap_or(0) != 1 {
            return None;
        }
        if let Some(Some(rest)) = m.remainders.get(k) {
            let fits = at(&*host, menu, slot).is_none()
                && filling(|| place.insert(host, tx, &ItemResource::of(rest), rest.count()).unwrap_or(0)) == rest.count();
            if !fits {
                let _ = ItemPlace::PlayerSlot { player, slot: 0 }.insert(host, tx, &ItemResource::of(rest), rest.count());
            }
        }
    }
    // The result slot: the crafted stack out, the next one in.
    let result_place = ItemPlace::MenuSlot { menu, slot: CRAFT_RESULT };
    if result_place.extract(host, tx, &ItemResource::of(&shown), shown.count()).unwrap_or(0) != shown.count() {
        return None;
    }
    let next_grid: Vec<Option<ItemStack>> = CRAFT_MATRIX.iter().map(|&i| at(&*host, menu, i)).collect();
    if let Some(next) = craft_match(&*host, player, next_grid) {
        filling(|| {
            let _ = result_place.insert(host, tx, &ItemResource::of(&next.output), next.output.count());
        });
    }
    Some(shown)
}

/// A click on the result with the cursor: the whole result onto an empty or matching cursor.
fn take_result_to_cursor(host: &mut dyn ServerHost, player: u128, menu: MenuRef) {
    let Some(result) = at(&*host, menu, CRAFT_RESULT) else { return };
    let cursor = menu.carried(&*host).flatten();
    if let Some(c) = &cursor {
        let max = host.max_stack_size(c.item()).unwrap_or(64);
        if !c.is_stackable_with(&result) || c.count() + result.count() > max {
            return;
        }
    }
    let _ = host.transaction(|host, tx| {
        let crafted = craft_once(host, tx, player, menu).ok_or(())?;
        let put = menu.cursor().insert(host, tx, &ItemResource::of(&crafted), crafted.count()).map_err(|_| ())?;
        if put == crafted.count() { Ok(()) } else { Err(()) }
    });
}

/// A number key on the result: into that hotbar slot when it is empty.
fn take_result_to_hotbar(host: &mut dyn ServerHost, player: u128, menu: MenuRef, hotbar: usize) {
    let target = menu_slot_of_player(hotbar);
    if at(&*host, menu, target).is_some() {
        return;
    }
    let _ = host.transaction(|host, tx| {
        let crafted = craft_once(host, tx, player, menu).ok_or(())?;
        let put = ItemPlace::MenuSlot { menu, slot: target }.insert(host, tx, &ItemResource::of(&crafted), crafted.count()).map_err(|_| ())?;
        if put == crafted.count() { Ok(()) } else { Err(()) }
    });
}

/// Throwing the result: one craft dropped at the player.
fn throw_result(host: &mut dyn ServerHost, player: u128, menu: MenuRef) {
    let crafted = host.transaction(|host, tx| craft_once(host, tx, player, menu).ok_or(()));
    if let (Ok(stack), Some(p)) = (crafted, host.player(player)) {
        let _ = p.drop_stack(host, stack, true);
    }
}

/// Shift-click on the result: craft again and again into the inventory while the whole result fits and the grid
/// still makes the same item (vanilla's retrySlotClick).
fn shift_result(host: &mut dyn ServerHost, player: u128, menu: MenuRef) {
    let players = player_targets();
    let Some(first) = at(&*host, menu, CRAFT_RESULT) else { return };
    for _ in 0..64 {
        let Some(result) = at(&*host, menu, CRAFT_RESULT) else { break };
        if !result.same_item(&first) {
            break;
        }
        let done = host.transaction(|host, tx| {
            let crafted = craft_once(host, tx, player, menu).ok_or(())?;
            if merge(host, tx, menu, &crafted, &players) == crafted.count() { Ok(()) } else { Err(()) }
        });
        if done.is_err() {
            break;
        }
    }
}

// ---- Buttons

/// `menu_button_valid`: the backpack menus take their five button ids (Flow::Cancel accepts).
pub(crate) fn button_valid(event: &mut MenuButtonValidEvent<'_>) -> Flow {
    if Source::of_menu(event.menu).is_some() && (BUTTON_EQUIP..=BUTTON_SPACE_UP).contains(&event.id) {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

/// `menu_button`: the equip / unequip / sleeping bag buttons wait for the player's tick (they close this menu);
/// the space bar's state applies at once.
pub(crate) fn button(event: &mut MenuButtonEvent<'_>) {
    let Some(source) = Source::of_menu(event.menu) else { return };
    let player = event.context.player;
    match event.context.id {
        BUTTON_SPACE_DOWN | BUTTON_SPACE_UP => with_sessions(|m| {
            if let Some(s) = m.get_mut(&player).filter(|s| s.source == source) {
                s.holding_space = event.context.id == BUTTON_SPACE_DOWN;
            }
        }),
        id @ (BUTTON_EQUIP | BUTTON_UNEQUIP | BUTTON_BED) => super::net::queue(player, super::net::Action::Button(id as u8)),
        _ => {}
    }
}

// ---- The player's tick: the menu stays valid (Java's detectAndSendChanges / isUseableByPlayer), and the tanks
// follow what abilities do to them.

pub(crate) fn tick(host: &mut dyn ServerHost, player: u128) {
    let Some(mut s) = session(player) else { return };
    let Some(p) = host.player(player) else {
        end_session(player);
        return;
    };
    let Some(menu) = p.container_menu(&*host).filter(|m| m.container_id(&*host) == Some(s.window)) else {
        end_session(player);
        return;
    };
    let valid = match s.source {
        Source::Holding => {
            p.selected_slot(&*host) == Some(s.hotbar)
                && ItemPlace::PlayerSlot { player, slot: s.hotbar as i32 }
                    .with_stack(host, |v| v.item())
                    .is_some_and(|k| k.id(&*host) == Some(BACKPACK))
        }
        Source::Wearing => crate::wearing::worn_kind(host, player) == Some(crate::wearing::WearableKind::Backpack),
        Source::Tile => {
            // TileAdventure.isUseableByPlayer: within 8 blocks.
            let near = s.tile.as_ref().is_some_and(|(dim, pos)| {
                p.entity().position(&*host).is_some_and(|e| {
                    let d: f64 = (0..3).map(|k| (e[k] - (f64::from(pos[k]) + 0.5)).powi(2)).sum();
                    d <= 64.0
                }) && p.dimension(&*host).is_some_and(|d| d.as_str() == dim.as_str())
            });
            near && s.tile.as_ref().is_some_and(|(dim, pos)| super::block::tile_data(host, dim, *pos).is_some())
        }
    };
    if !valid {
        // The backpack left: what the menu shows is already in it; nothing more is written.
        end_session(player);
        let _ = menu.close_container(host);
        return;
    }
    s.age = s.age.wrapping_add(1);
    with_sessions(|m| {
        if let Some(x) = m.get_mut(&player) {
            x.age = s.age;
        }
    });
    // Abilities fill and drain tanks (a cow's milk, a melon's juice): show them every 10 ticks.
    if s.age % 10 == 0
        && let Some(data) = load_target(host, player, &s)
    {
        let pack = Pack::load_settings(&data);
        send_tanks(host, player, encode_tanks(&pack.left, &pack.right));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fluid_names_round_trip() {
        let mut d = vec![0; DATA_SLOTS];
        encode_name("adventurebackpack:mushroom_stew", &mut d[D_LEFT_NAME..D_LEFT_NAME + NAME_INTS]);
        assert_eq!(decode_name(&d, D_LEFT_NAME), "adventurebackpack:mushroom_stew");
        assert_eq!(decode_name(&d, D_RIGHT_NAME), "");
    }
}
