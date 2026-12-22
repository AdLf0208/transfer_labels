//! Transfer Labels for Horizon: a label on a block face moves items between two containers.
//!
//! Upstream (see `FINDINGS.md`) keeps its labels in a level `SavedData` and works one on
//! `LevelTickEvent.Pre`; attaches one with `TransferLabelItem.useOn`; removes one from
//! `LabelInteractEvents`; and configures one in a Titanium GUI. Here a label is a level
//! [`AttachmentType`], the tick is [`Hooks::level_tick_pre`], attaching and removing are
//! [`Hooks::right_click_block`] / [`Hooks::left_click_block`], and `/transfer_labels` stands in
//! for the GUI (`notes.md` carries that gap).
//!
//! The label's rules — its rate, its amount, its filter, the regulating budget, the block pair
//! it joins, its saved text and the command grammar — live in [`runtime`], byte-identical to
//! the retired `.hnmod` bundle's `runtime.rs`. This file only converts between the SDK's values
//! and the runtime's: an item handler's slots, a clicked face, a parsed command.

pub mod runtime;

use std::sync::{Arc, Mutex};

use mod_api::{
    self, AttachmentCodec, AttachmentError, AttachmentType, BlockChangedEvent, BlockClick,
    Capability, ClientHost, ClientTickPostEvent, CommandArgumentValue, CommandInvocation,
    CommandSource, Compound, ContainerMouseInput, ContainerMouseInputPreEvent, Direction, FLUIDS,
    Flow, FluidResource, Hand, Holder, Hooks, HostSide, HostTransaction, ITEM_FLUIDS, ITEM_ITEMS,
    ITEMS, Identifier, InteractionResult, ItemKey, ItemPlace, ItemResource, ItemStack,
    LeftClickBlockEvent, LevelDimension, LevelHost, LevelRef, LevelTickPreEvent, LightCoords,
    MenuClickedEvent, MenuClosedEvent, MenuKey, MenuPart, MenuRef, MenuReplace, MenuScreenEvent,
    MenuSlotPlace, ModelBakingCompletedEvent, ModelInstance, ModelRef, Overlay, PlayerRef,
    RegisterCommandsEvent, RegisterRuntimeSpritesEvent, Registrar, RegistrationContext,
    ResourceHandler, RightClickBlockEvent, RunModCommandEvent, RuntimeSprite, Screen,
    ScreenRenderPostEvent, ServerHost, StandaloneModelsEvent, SubmitCustomGeometryEvent, Tag,
    TagKey, Text, TextureAtlas, Transaction, move_resources,
};

use crate::runtime::{
    ACCESSOR_ITEM, AMOUNT_UPGRADES, Billboard, ClickState, Clicked, Command, Drag, Face,
    FilterEntry, FilterKind, FilterMode, LIST_PAGE_SIZE, LabelConfig, LabelFlow, LabelKey,
    LabelStore, MENU_AMOUNT_SLOT, MENU_INVENTORY_SLOTS, MENU_KIND_SLOT, MENU_SLOTS,
    MENU_SPEED_SLOT, MENU_WHITELIST_SLOT, MenuTarget, PICKUP, QUICK_MOVE, SPEED_UPGRADES, SWAP,
    Slot, Stack, TagScroll, billboards, click_fluid_filter, click_menu_state, filter_slot_extract,
    filter_slot_insert, hotbar_index, in_rect, is_label_item, keep_item_tags, label_from_title,
    list_page, menu_target, menu_title, multiplier_after_screen, name_fluid_into_filter,
    next_multiplier, number_key_fluid_filter, scroll_tags, step_button, step_command, step_label,
    wheel_step, within_reach,
};

/// The command root, as the command tree and `/transfer_labels …` spell it.
const COMMAND: &str = "transfer_labels";

/// The menu type the label's menu is: a content menu of the port's own, declared by
/// `data/transfer_labels/horizon/menu/label_menu.json`.
const LABEL_MENU_ID: &str = "transfer_labels:label_menu";

/// The filter grid: the menu slots the label's menu backs with the label's own
/// storage (`player_back_mod_menu_slots`). A fluid label keeps them the mod's
/// own: its grid takes the bucket in hand as a ghost entry instead.
const FILTER_SLOTS: usize = MENU_WHITELIST_SLOT;

/// How many label items one removal may hand back at most (`1 + 63 + 38`).
const MAX_GIVEN: u32 = 1 + AMOUNT_UPGRADES + SPEED_UPGRADES;

/// The reach a player with no `minecraft:block_interaction_range` attribute is treated as
/// having: vanilla's 4.5 blocks.
const REACH_FALLBACK: f64 = 4.5;

/// What one stack gives back when the game has no answer for the item's own limit.
const FALLBACK_MAX_STACK: u32 = 64;

/// The command's usages, as the retired bundle declared them (API 8). The argument kinds are
/// the ones its grammar reads: a block position, a face word, and words the runtime validates
/// itself, so a caller that mistypes still gets the runtime's refusal rather than a parser's.
const USAGES: [&str; 10] = [
    "transfer_labels list",
    "transfer_labels info <pos:block_pos> <face:word>",
    "transfer_labels filter <pos:block_pos> <face:word> <mode:word>",
    "transfer_labels type <pos:block_pos> <face:word> <kind:word>",
    "transfer_labels entry <pos:block_pos> <face:word> <slot:integer> <item:id> [count:integer]",
    "transfer_labels clear <pos:block_pos> <face:word> <slot:integer>",
    "transfer_labels step <pos:block_pos> <face:word> <slot:integer> <by:integer>",
    "transfer_labels amount <pos:block_pos> <face:word> <amount:integer>",
    "transfer_labels speed <pos:block_pos> <face:word> <speed:integer>",
    "transfer_labels remove <pos:block_pos> <face:word>",
];

/// Every label of one level: upstream's `LabelStorage` `SavedData`, as a level attachment.
///
/// The holder is the level the game has in place — during `level_tick_pre` that is the ticking
/// level, and inside a player's hook or command it is that player's level — so every dimension
/// keeps its own labels, as upstream's per-level `SavedData` does.
static LABELS: AttachmentType<LabelStore> = AttachmentType {
    namespace: "transfer_labels",
    name: "labels",
    default: LabelStore::default,
    codec: Some(AttachmentCodec {
        encode: encode_store,
        decode: decode_store,
    }),
    copy_on_death: false,
    // The client draws each label's billboard from this store, so every write
    // goes to the clients that see the level (upstream ships a sync packet for
    // the same reason). `AttachmentType::set` queues the sync itself.
    sync: true,
};

/// The mod keeps no state of its own: every label lives in the level's attachment, so one
/// `Default` instance serves the session. The one field is the block changes heard since
/// each level last ticked: `block_changed`'s host is a read-only level, so the label
/// removal it implies runs at the next `level_tick_pre`, where the port holds a writable
/// server host. The second is the label menus this mod opened, so a click or a close can
/// be matched to its label.
#[derive(Default)]
struct Mod {
    changed: Mutex<Vec<(LevelDimension, [i32; 3])>>,
    /// Shared with the item capability provider the menu's backed slot resolves
    /// through: a provider is registered once and outlives this value, so the
    /// table it reads is an `Arc`.
    open: Arc<Mutex<Vec<OpenMenu>>>,
    /// The billboards of the level this client is in, refreshed every client
    /// tick from the synced label attachment: the render hooks get a
    /// read-only host, so the read happens on the tick.
    billboards: Mutex<Vec<BillboardDraw>>,
    /// The label menu this client has open, refreshed on the same tick: the
    /// drawing hooks read it instead of the host's store.
    screen: Mutex<Option<LabelScreen>>,
    /// The wheel's step multiplier, cycled by the step button the client draws.
    multiplier: Mutex<u32>,
    /// The baked model of each icon in [`ICONS`], resolved once per resource
    /// load (a reload rebakes them; an old handle answers `StaleModel`).
    models: Mutex<Vec<Option<ModelRef>>>,
}

/// The label menu this client has open, as the drawing hooks read it: which
/// label it shows, whether it moves fluids, and its entries, copied from the
/// synced label store on the client tick.
#[derive(Clone, Debug, PartialEq)]
struct LabelScreen {
    key: LabelKey,
    fluid: bool,
    entries: Vec<Option<FilterEntry>>,
}

/// One label's billboard as the client draws it: the icon its flow names and
/// where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BillboardDraw {
    flow: LabelFlow,
    billboard: Billboard,
}

/// One label icon the client draws: the flow it stands for, the standalone
/// model that bakes it, the block sprite its texture is stitched as and that
/// texture's bytes (the label item's own carried art).
struct LabelIcon {
    flow: LabelFlow,
    model: &'static str,
    sprite: &'static str,
    png: &'static [u8],
}

/// The four label icons, in [`LabelFlow`] order: each flow's own carried item
/// texture on a flat quad model.
const ICONS: [LabelIcon; 4] = [
    LabelIcon {
        flow: LabelFlow::Extract,
        model: "transfer_labels:billboard/itemstack_extract",
        sprite: "transfer_labels:block/itemstack_extract",
        png: include_bytes!(
            "../assets/transfer_labels/textures/item/itemstack_extract_transfer_label.png"
        ),
    },
    LabelIcon {
        flow: LabelFlow::Insert,
        model: "transfer_labels:billboard/itemstack_insert",
        sprite: "transfer_labels:block/itemstack_insert",
        png: include_bytes!(
            "../assets/transfer_labels/textures/item/itemstack_insert_transfer_label.png"
        ),
    },
    LabelIcon {
        flow: LabelFlow::FluidExtract,
        model: "transfer_labels:billboard/fluidstack_extract",
        sprite: "transfer_labels:block/fluidstack_extract",
        png: include_bytes!(
            "../assets/transfer_labels/textures/item/fluidstack_extract_transfer_label.png"
        ),
    },
    LabelIcon {
        flow: LabelFlow::FluidInsert,
        model: "transfer_labels:billboard/fluidstack_insert",
        sprite: "transfer_labels:block/fluidstack_insert",
        png: include_bytes!(
            "../assets/transfer_labels/textures/item/fluidstack_insert_transfer_label.png"
        ),
    },
];

/// One label menu this mod opened: the game's window id, the player it is for, the
/// label it shows, and the quick-craft drag in progress in it (a drag is three
/// clicks, so its state lives between them; a closed menu drops it).
#[derive(Clone, Debug, PartialEq, Eq)]
struct OpenMenu {
    uuid: u128,
    window: i32,
    key: LabelKey,
    drag: Option<Drag>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Declares the label menu's screen and the item capability the menu's backed
    /// slot resolves through: the label's filter storage, reached from the item
    /// the player holds while its menu is open.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        r.menu_part(LABEL_MENU_ID, LabelMenuPart);
        let mut items = vec![ACCESSOR_ITEM];
        for flow in [
            LabelFlow::Extract,
            LabelFlow::Insert,
            LabelFlow::FluidExtract,
            LabelFlow::FluidInsert,
        ] {
            items.push(flow.item_id());
        }
        for item in items {
            let open = Arc::clone(&self.open);
            r.item_capability(&ITEM_ITEMS, item, move |_host, place| {
                // A HeldItem backing asks through the inventory slot holding the
                // stack (`ItemPlace::PlayerSlot`); a hand query names the hand.
                let player = match place {
                    ItemPlace::PlayerSlot { player, .. } | ItemPlace::PlayerHand { player, .. } => {
                        *player
                    }
                    _ => return None,
                };
                let menus = open.lock().ok()?;
                let menu = menus.iter().find(|menu| menu.uuid == player)?;
                let key = menu.key;
                let handler: Box<dyn ResourceHandler<ItemResource>> =
                    Box::new(FilterStorage { key });
                Some(handler)
            });
        }
    }

    /// A level's tick pass (upstream's `LevelTickEvent.Pre`): every due label in that level
    /// moves its items, and the labels of blocks broken since the last pass come off. Only
    /// the server owns the labels and the containers.
    fn level_tick_pre(&self, host: HostSide, event: &mut LevelTickPreEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        remove_changed_labels(&self.changed, host, event.level);
        tick_level(host, event.level);
        let store = read_labels(host);
        close_lost_menus(&self.open, host, &store);
    }

    /// A block was broken or replaced (`block_changed`): the labels stuck to it die with
    /// it. Only a different block counts - a chest that turns to face another way keeps
    /// its label. The removal itself waits for the level's next tick: this hook's host is
    /// a read-only level, and the labels are an attachment only a writable host owns.
    fn block_changed(&self, level: &dyn LevelHost, event: &mut BlockChangedEvent) {
        let old = level.state_block(event.old);
        let new = level.state_block(event.new);
        if old == new || old == Some(AIR) {
            return;
        }
        if let Ok(mut changed) = self.changed.lock() {
            changed.push((event.dimension, [event.pos.x, event.pos.y, event.pos.z]));
        }
    }

    /// A right click with the label item in hand (`TransferLabelItem.useOn`): the label sticks
    /// to the clicked face, one item is used up, and the click stops there so a chest behind it
    /// does not open. `SuccessServer` is vanilla's server-side `SUCCESS`: the server swings the
    /// hand, which the retired bundle did not do.
    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        if !attach(host, event.click, &self.open) {
            return Flow::Continue;
        }
        *event.cancellation_result = InteractionResult::SuccessServer;
        Flow::Cancel
    }

    /// A left click on a labelled face with the label item in hand (`LabelBlock.remove`): the
    /// label comes off with the copies its upgrades stood for, and the block is not broken.
    fn left_click_block(&self, host: &mut dyn ServerHost, event: &mut LeftClickBlockEvent) -> Flow {
        if remove_clicked(host, event.pos, event.face) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// A click in a menu this mod opened (`native_menu_clicked`): the game moves nothing
    /// itself, so the label's slots edit it and the player's inventory slots move what is on
    /// the cursor (`runtime::click_menu`). A click on a menu whose label is gone closes it.
    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        let Some(menu_state) = open_menu(&self.open, event.uuid, event.window) else {
            return;
        };
        let key = menu_state.key;
        let drag = menu_state.drag;
        let mut store = read_labels(host);
        let Some(label) = store.get(&key).cloned() else {
            // The label was removed (its block broke) while its menu stayed open.
            host.close_menu(event.uuid);
            return;
        };
        let Some(menu) = host.menu(event.uuid, event.window) else {
            return;
        };
        let Some(player) = host.player(event.uuid) else {
            return;
        };
        let target = menu_target(event.slot);
        // A filter slot backed into the menu with the label's own storage owns
        // the clicks the storage itself handles (a plain pickup, a shift-click):
        // the engine moves those through the backing, so the mod stays out of
        // them. The menu-level modes (a double-click collect, a drag, a clone, a
        // number key, a throw) are still the mod's to answer, as the pin says.
        if !label.flow.is_fluid()
            && (event.mode == PICKUP || event.mode == QUICK_MOVE)
            && let MenuTarget::Filter(index) = target
            && index < FILTER_SLOTS
        {
            return;
        }
        let cursor = menu
            .carried(&*host)
            .flatten()
            .map(|stack| menu_stack(&*host, &stack));
        // The player's 36 slots, as the shift and number-key rules see them.
        let inventory: Vec<Option<Stack>> = (0..MENU_INVENTORY_SLOTS)
            .map(|index| {
                menu.slot(&*host, MENU_SLOTS + index)
                    .flatten()
                    .map(|stack| menu_stack(&*host, &stack))
            })
            .collect();
        let slot_stack = match target {
            MenuTarget::Inventory(index) => inventory.get(index).cloned().flatten(),
            _ => None,
        };
        let before = menu_view(host, &label);
        let mut edited = label.clone();
        let clicked = match target {
            // A fluid label's grid names fluids, not items: its slot is a ghost
            // one that holds no item, so only the two clicks that write it are
            // carried. A plain pickup names the cursor's fluid
            // (`FluidFilter.setFilter`), a number key the hotbar stack's, and
            // every other mode (a shift move or a drop out of the slot) moves
            // nothing, as a ghost slot refuses pickup.
            MenuTarget::Filter(index) if label.flow.is_fluid() => {
                match event.mode {
                    SWAP => {
                        let held = hotbar_index(event.button)
                            .and_then(|slot| fluid_of(host, &ItemPlace::MenuSlot { menu, slot }));
                        let tag = held
                            .as_ref()
                            .and_then(|(fluid, _)| fluid_first_tag(&*host, fluid));
                        if let Some(slot) = edited.entries.get_mut(index) {
                            number_key_fluid_filter(slot, held, tag.as_deref());
                        }
                    }
                    PICKUP => {
                        let held = fluid_held(host, menu, &cursor);
                        let tag = held
                            .as_ref()
                            .and_then(|(fluid, _)| fluid_first_tag(&*host, fluid));
                        if let Some(slot) = edited.entries.get_mut(index) {
                            click_fluid_filter(slot, cursor.as_ref(), held, tag.as_deref());
                        }
                    }
                    _ => {}
                }
                Clicked {
                    cursor: cursor.clone(),
                    slot: None,
                    moved: Vec::new(),
                    dropped: Vec::new(),
                }
            }
            // A shift move of a bucket from the player's inventory names its
            // fluid in the ghost grid, as the grid's own pickup click does
            // (`FluidFilter.setFilter`): the entry keeps the fluid, its amount
            // and one of its tags, and the bucket is not moved - a fluid grid
            // holds no item to take.
            MenuTarget::Inventory(index) if label.flow.is_fluid() && event.mode == QUICK_MOVE => {
                let place = ItemPlace::MenuSlot {
                    menu,
                    slot: MENU_SLOTS + index,
                };
                let held = fluid_of(host, &place);
                let tag = held
                    .as_ref()
                    .and_then(|(fluid, _)| fluid_first_tag(&*host, fluid));
                if let Some((fluid, amount)) = held {
                    name_fluid_into_filter(&mut edited.entries, &fluid, amount, tag.as_deref());
                }
                Clicked {
                    cursor: cursor.clone(),
                    slot: None,
                    moved: Vec::new(),
                    dropped: Vec::new(),
                }
            }
            _ => {
                let max_of = |item: &str| {
                    stack_limit(item_key(&*host, item).and_then(|key| host.max_stack_size(key)))
                };
                let mut state = ClickState {
                    drag,
                    creative: player.has_infinite_materials(&*host).unwrap_or(false),
                };
                let clicked = click_menu_state(
                    &mut edited,
                    target,
                    event.button,
                    event.mode,
                    cursor.clone(),
                    slot_stack,
                    &inventory,
                    &max_of,
                    &mut state,
                );
                set_drag(&self.open, event.uuid, event.window, state.drag);
                // A grid click that wrote an entry keeps one of the stack's own
                // tags beside it (`TagFilterExtra.initTag`), so the `tag` kind
                // matches that tag's members; a quick-craft drag writes entries
                // with no tag of their own and lands here too.
                if !label.flow.is_fluid() {
                    keep_item_tags(&label, &mut edited, &|item| item_first_tag(&*host, item));
                }
                // A kind-button click on a tag label scrolls every entry's kept
                // tag through the tags of the item (or fluid) it holds
                // (`TagFilterExtra.nextTag`/`previousTag`); the scroll reads each
                // distinct item once, since a call walks every tag.
                if let MenuTarget::Kind = target
                    && edited.kind == FilterKind::Tag
                {
                    let scroll = if event.button == 1 {
                        TagScroll::Previous
                    } else {
                        TagScroll::Next
                    };
                    let fluid = label.flow.is_fluid();
                    scroll_tags(&mut edited, scroll, &|id| tag_names(&*host, fluid, id));
                }
                clicked
            }
        };
        let after = menu_view(host, &edited);
        let mut writes: Vec<(usize, Option<Stack>)> = before
            .into_iter()
            .zip(after)
            .enumerate()
            .filter(|(_, (old, new))| old != new)
            .map(|(index, (_, new))| (index, new.map(|stack| menu_stack(&*host, &stack))))
            .collect();
        // The player's own slots are not part of the label's view: the click says
        // which of them it wrote.
        if let MenuTarget::Inventory(_) = target
            && let Some(slot) = clicked.slot.clone()
        {
            writes.push((event.slot as usize, slot));
        }
        for (index, stack) in &clicked.moved {
            if *index >= MENU_SLOTS {
                writes.push((*index, stack.clone()));
            }
        }
        let cursor_after = clicked.cursor.clone();
        let committed: Result<(), ()> = host.transaction(|host, tx| {
            let menu = host.menu(event.uuid, event.window).ok_or(())?;
            for (index, stack) in &writes {
                set_menu_slot(host, tx, menu, *index, stack)?;
            }
            if cursor_after != cursor {
                set_place(host, tx, &ItemPlace::PlayerCursor { menu }, &cursor_after)?;
            }
            Ok(())
        });
        if committed.is_ok() {
            // The world is only changed after the menu is: a drop is not rolled back, so
            // it runs once the slots it came from are committed.
            for stack in &clicked.dropped {
                toss(host, player, stack);
            }
            if edited != label {
                store.insert(key, edited.clone());
                write_labels(host, &store);
                // The game mirrors a backed menu slot to the client after the clicks it
                // answers itself and after an `ItemPlace` write to the storage's own
                // backend - not after a write through the storage's handler, which is what
                // this click is. Back the slots again so the screen shows what the click
                // wrote instead of the stack it was opened with.
                back_filter_slot(host, player, event.window, &edited);
            }
        }
    }

    /// The menu closed (the player closed it, another menu opened, the player left):
    /// forget it, so a later click or close cannot match a stale window.
    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        if let Ok(mut open) = self.open.lock() {
            open.retain(|menu| !(menu.uuid == event.uuid && menu.window == event.window));
        }
    }

    /// Declares `/transfer_labels …`, the configuration path this slice has instead of the GUI.
    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        for usage in USAGES {
            event.commands.push(mod_api::Command::new(usage));
        }
    }

    /// Runs `/transfer_labels …` for the player who typed it. The dispatcher has already
    /// resolved the arguments; they are turned back into the words the runtime's grammar reads.
    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let CommandSource::Player { player, .. } = *event.source else {
            return Flow::Continue;
        };
        let words = words_of(event.command);
        if words.first().map(String::as_str) != Some(COMMAND) {
            return Flow::Continue;
        }
        let borrowed: Vec<&str> = words.iter().map(String::as_str).collect();
        match Command::parse(&borrowed) {
            Err(usage) => tell(host, player, usage),
            Ok(command) => {
                // An editing command is the other route to the state the open menu
                // shows, so the menu is rewritten from the label after it: a slot the
                // command changed is the slot the player then sees.
                let edits = matches!(
                    &command,
                    Command::Filter { .. }
                        | Command::Kind { .. }
                        | Command::Entry { .. }
                        | Command::Clear { .. }
                        | Command::Step { .. }
                        | Command::Amount { .. }
                        | Command::Speed { .. }
                );
                run_command(host, player, command);
                if edits {
                    refresh_open_menu(host, &self.open, player);
                }
            }
        }
        Flow::Cancel
    }

    /// The icons' textures: the label items' carried art, stitched into the
    /// block atlas under the names the billboard models read.
    fn register_runtime_sprites(
        &self,
        _context: &mod_api::RegistrationContext,
        event: &mut RegisterRuntimeSpritesEvent<'_>,
    ) {
        for icon in &ICONS {
            let Ok(id) = Identifier::parse(icon.sprite) else {
                continue;
            };
            event.sprites.push(RuntimeSprite {
                atlas: TextureAtlas::Blocks,
                id,
                png: icon.png.to_vec(),
            });
        }
    }

    /// The billboard models: one flat quad per label icon, baked from the port's
    /// own model files. Upstream draws the label item's texture on the face
    /// (`LabelClientEvents.onRender`); this is the same square as a world model.
    fn standalone_models(
        &self,
        _context: &mod_api::RegistrationContext,
        event: &mut StandaloneModelsEvent<'_>,
    ) {
        for icon in &ICONS {
            event.models.push(icon.model.to_string());
        }
    }

    /// Every successful model load: resolve the icons' models to the handles
    /// the billboard draws.
    fn model_baking_completed(
        &self,
        host: &mut dyn ClientHost,
        _event: &mut ModelBakingCompletedEvent,
    ) {
        let assets = host.render_assets();
        let resolved: Vec<Option<ModelRef>> = ICONS
            .iter()
            .map(|icon| {
                let id = Identifier::parse(icon.model).ok()?;
                assets.model(&id).ok()
            })
            .collect();
        *self
            .models
            .lock()
            .expect("the billboard model lock is held for one load") = resolved;
    }

    /// Once a client tick: refresh the billboards from the level's synced
    /// labels. The render hooks get a read-only host, so the read is here.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        let mut draws = self
            .billboards
            .lock()
            .expect("the billboard lock is held for one tick");
        draws.clear();
        let mut screen = self
            .screen
            .lock()
            .expect("the label screen lock is held for one tick");
        // The menu this client had open last tick: a menu that just opened is a
        // fresh one, and the wheel's multiplier starts over for it.
        let was_open = screen.take().map(|screen| screen.key);
        if host.local_player().is_none() {
            return;
        }
        let Ok(store) = LABELS.get_existing(host.attachments(), Holder::Level) else {
            return;
        };
        let Some(store) = store else {
            return;
        };
        draws.extend(
            billboards(&store)
                .into_iter()
                .map(|(flow, billboard)| BillboardDraw { flow, billboard }),
        );
        // The label menu the player has open: the extra the server sent with it
        // (or, for a menu opened before this version, the title) names the
        // label, and the synced store has that label's entries. A menu of
        // anything else (another chest, the inventory) names no label and draws
        // nothing.
        let from_extra = host
            .screen_extra_data()
            .and_then(|extra| String::from_utf8(extra).ok())
            .and_then(|text| LabelKey::parse(&text));
        if let Some(key) =
            from_extra.or_else(|| host.screen_title().as_deref().and_then(label_from_title))
            && let Some(label) = store.get(&key)
        {
            *screen = Some(LabelScreen {
                key,
                fluid: label.flow.is_fluid(),
                entries: label.entries.clone(),
            });
            // One multiplier serves every menu, so a menu that just opened
            // starts it over (upstream's scroll amount is per slot).
            let mut multiplier = self
                .multiplier
                .lock()
                .expect("the step lock is held for one tick");
            *multiplier = multiplier_after_screen(*multiplier, was_open, Some(key));
        }
    }

    /// One frame of world geometry: each label's icon on the face it covers,
    /// as upstream draws it - the whole face, just off it, full bright.
    fn submit_custom_geometry(
        &self,
        _host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        let models = self
            .models
            .lock()
            .expect("the billboard model lock is held for one frame");
        let draws = self
            .billboards
            .lock()
            .expect("the billboard lock is held for one frame");
        for (icon, model) in ICONS.iter().zip(models.iter()) {
            let Some(model) = *model else {
                continue;
            };
            let instances: Vec<ModelInstance> = draws
                .iter()
                .filter(|draw| draw.flow == icon.flow)
                .map(|draw| {
                    ModelInstance::new(
                        draw.billboard.origin,
                        draw.billboard.transform,
                        0xFFFF_FFFF,
                        LightCoords::FULL_BRIGHT,
                        Overlay::NONE,
                    )
                })
                .collect();
            if instances.is_empty() {
                continue;
            }
            // A refusal (the view's budget is spent) draws nothing this frame;
            // the next frame asks again.
            let _ = event.draw.draw_model_instances(model, &instances);
        }
    }

    /// The client half of the label's screen, drawn over the stock chest screen:
    /// a fluid entry as the fluid (with its millibuckets), every entry's number,
    /// and the mod's own step button. The pin's mod screen cannot show a menu
    /// (notes.md records the gate), so this rides the container screen's hooks.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let screen = self
            .screen
            .lock()
            .expect("the label screen lock is held for one frame")
            .clone();
        let Some(label) = screen else {
            return;
        };
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let Some(boxes) = menu.slot_boxes(host) else {
            return;
        };
        for (index, entry) in label.entries.iter().enumerate() {
            let Some(entry) = entry else {
                continue;
            };
            let Some(Some([x, y, ..])) = boxes.get(index).copied() else {
                continue;
            };
            if label.fluid {
                // The slot frame and then the fluid over it: the stock screen
                // drew the bucket that holds it, which is not what the entry is.
                let _ = event.draw.sprite(
                    "gui/sprites/container/slot",
                    [0.0, 0.0, 18.0, 18.0],
                    [x - 1.0, y - 1.0, 18.0, 18.0],
                    None,
                );
                event.draw.fluid(&entry.item, [x, y], 16.0);
            }
            event.draw.text(
                &entry.count.to_string(),
                [x + 1.0, y + 7.0],
                0xFFFF_FFFF,
                true,
            );
        }
        let Some(panel) = menu_panel(&boxes) else {
            return;
        };
        let rect = step_button(panel);
        let multiplier = *self
            .multiplier
            .lock()
            .expect("the step lock is held for one frame");
        let _ = event.draw.widget_button(
            rect,
            &Text::literal(step_label(multiplier)),
            true,
            in_rect(rect, event.screen.mouse),
        );
    }

    /// The wheel over a filter slot steps that entry through `/transfer_labels
    /// step` (the server half applies it), and a press on the step button cycles
    /// the wheel's step. Both are cancelled so the stock screen does nothing
    /// with them.
    fn container_mouse_input_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ContainerMouseInputPreEvent,
    ) -> Flow {
        let Some(key) = host.screen_title().as_deref().and_then(label_from_title) else {
            return Flow::Continue;
        };
        let multiplier = *self
            .multiplier
            .lock()
            .expect("the step lock is held for one input");
        match event.input {
            ContainerMouseInput::Scroll([_, y]) if y != 0.0 => {
                let Some(slot) = event.menu.hovered_slot(host) else {
                    return Flow::Continue;
                };
                let MenuTarget::Filter(_) = menu_target(slot as i32) else {
                    return Flow::Continue;
                };
                let fluid = {
                    let screen = self
                        .screen
                        .lock()
                        .expect("the label screen lock is held for one input");
                    match screen.as_ref() {
                        Some(screen) if screen.key == key => screen.fluid,
                        _ => return Flow::Continue,
                    }
                };
                let step = wheel_step(fluid, multiplier) as i32;
                let by = if y > 0.0 { step } else { -step };
                let line = format!("/{}", step_command(key, slot, by));
                match host.send_chat(&line) {
                    Ok(()) => Flow::Cancel,
                    Err(_) => Flow::Continue,
                }
            }
            ContainerMouseInput::Button {
                button: 0,
                pressed: true,
            } => {
                let Some(panel) = event
                    .menu
                    .slot_boxes(host)
                    .and_then(|boxes| menu_panel(&boxes))
                else {
                    return Flow::Continue;
                };
                if !in_rect(step_button(panel), host.cursor()) {
                    return Flow::Continue;
                }
                if let Ok(mut multiplier) = self.multiplier.lock() {
                    *multiplier = next_multiplier(*multiplier);
                }
                Flow::Cancel
            }
            _ => Flow::Continue,
        }
    }
}

/// The menu's panel rectangle from its slot boxes: vanilla's slot 0 sits 8 in
/// and 18 down from the panel's corner, 176 wide whatever the rows.
fn menu_panel(boxes: &[Option<[f32; 4]>]) -> Option<[f32; 4]> {
    let [x, y, ..] = boxes.first().copied().flatten()?;
    Some([x - 8.0, y - 18.0, 176.0, 222.0])
}

// ---------------------------------------------------------------------------
// The level's labels (`LabelStorage.save`/`load`)
// ---------------------------------------------------------------------------

/// A compound's member by name. `Compound` is keyed by the engine's `JavaString`, which a mod
/// cannot build, so the lookup decodes the keys instead.
fn member<'a>(compound: &'a Compound, name: &str) -> Option<&'a Tag> {
    compound
        .iter()
        .find(|(key, _)| key.to_string_lossy() == name)
        .map(|(_, value)| value)
}

/// `LabelStorage.save`: one string per label, keyed by its position and face.
fn encode_store(store: &LabelStore) -> Result<Compound, AttachmentError> {
    let records = store.encode();
    let labels = Tag::compound(
        records
            .iter()
            .map(|(key, text)| (key.as_str(), Tag::String(text.as_str().into()))),
    );
    match Tag::compound([("labels", labels)]) {
        Tag::Compound(root) => Ok(root),
        _ => Err(AttachmentError::Encode),
    }
}

/// `LabelStorage.load`: a record this version cannot read is dropped, as upstream's loader
/// keeps going; a `labels` member of the wrong shape is a decode error, not an empty store.
fn decode_store(root: &Compound) -> Result<LabelStore, AttachmentError> {
    match member(root, "labels") {
        None => Ok(LabelStore::default()),
        Some(Tag::Compound(labels)) => {
            let records: Vec<(String, String)> = labels
                .iter()
                .filter_map(|(key, tag)| match tag {
                    Tag::String(text) => Some((key.to_string_lossy(), text.to_string_lossy())),
                    _ => None,
                })
                .collect();
            Ok(LabelStore::decode(&records))
        }
        Some(_) => Err(AttachmentError::Decode),
    }
}

/// The level's labels, or an empty store where it has none yet.
fn read_labels(host: &mut dyn ServerHost) -> LabelStore {
    LABELS
        .get_existing(host.attachments(), Holder::Level)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Writes the level's labels back; false where the level cannot hold them.
fn write_labels(host: &mut dyn ServerHost, store: &LabelStore) -> bool {
    LABELS
        .set(host.attachments(), Holder::Level, store.clone())
        .is_ok()
}

// ---------------------------------------------------------------------------
// Block changes (`block_changed` -> the labels of a broken block)
// ---------------------------------------------------------------------------

/// The block id air is spelled with. A change *from* it put a block where no label can
/// have been: a label is attached by clicking an existing block.
const AIR: &str = "minecraft:air";

/// Applies the block changes heard since this level last ticked: a label whose block no
/// longer answers the resource it moves (the block was broken or replaced) comes off. A
/// block that changes into a sibling keeps the label - a cauldron's contents change its
/// block id (`cauldron` to `lava_cauldron`) while the block is still there, which is why
/// the test is the capability and not the id.
///
/// Only this level's entries are taken: one position can carry a label in each
/// dimension, so another dimension's changes wait for its own tick. The store is
/// written once, and only when it changed.
fn remove_changed_labels(
    changed: &Mutex<Vec<(LevelDimension, [i32; 3])>>,
    host: &mut dyn ServerHost,
    level: LevelRef,
) {
    let Ok(mut queue) = changed.lock() else {
        return;
    };
    if queue.is_empty() {
        return;
    }
    let dimension = level.dimension().id(host);
    let mut positions = Vec::new();
    let mut kept = Vec::with_capacity(queue.len());
    for (where_, pos) in queue.drain(..) {
        if dimension_matches(dimension.as_deref(), where_) {
            positions.push(pos);
        } else {
            kept.push((where_, pos));
        }
    }
    *queue = kept;
    drop(queue);
    if positions.is_empty() {
        return;
    }
    let mut store = read_labels(host);
    if store.is_empty() {
        return;
    }
    let mut removed = 0;
    for pos in positions {
        removed += store.remove_at_where(pos, |key, label| {
            still_answers(host, level, *key, label.flow.is_fluid())
        });
    }
    if removed > 0 {
        write_labels(host, &store);
    }
}

/// Whether the block a label is stuck to still answers the resource the label moves on
/// the face it is stuck to: the same capability the tick asks for, so a label the tick
/// could no longer work from is the one removed.
fn still_answers(host: &mut dyn ServerHost, level: LevelRef, key: LabelKey, fluid: bool) -> bool {
    let side = Some(direction(key.from_face()));
    if fluid {
        level.capability(host, &FLUIDS, key.pos, side).is_some()
    } else {
        level.capability(host, &ITEMS, key.pos, side).is_some()
    }
}

// ---------------------------------------------------------------------------
// The tick (`LabelInstance.work` → `ItemFilter.work`)
// ---------------------------------------------------------------------------

/// One server level's tick: run every label whose interval the level's game time reaches.
fn tick_level(host: &mut dyn ServerHost, level: LevelRef) {
    let store = read_labels(host);
    if store.is_empty() {
        return;
    }
    let Some(now) = level.game_time(&*host) else {
        return;
    };
    let due: Vec<LabelKey> = store
        .keys()
        .copied()
        .filter(|key| store.get(key).is_some_and(|label| label.is_due(now)))
        .collect();
    for key in due {
        let Some(label) = store.get(&key) else {
            continue;
        };
        move_once(host, level, key, label);
    }
}

/// One label's activation: the label's flow names which of its two blocks is the source
/// and which the destination, and the move is one transaction, so an item (or fluid) the
/// destination refuses stays in its slot and nothing is lost.
fn move_once(host: &mut dyn ServerHost, level: LevelRef, key: LabelKey, label: &LabelConfig) {
    let (source_at, sink_at) = key.endpoints(label.flow);
    if !level.is_loaded(&*host, source_at.pos) || !level.is_loaded(&*host, sink_at.pos) {
        return;
    }
    if label.flow.is_fluid() {
        move_fluid_once(host, level, source_at, sink_at, label);
        return;
    }
    let Some(source) =
        level.capability(host, &ITEMS, source_at.pos, Some(direction(source_at.face)))
    else {
        return;
    };
    let Some(destination) =
        level.capability(host, &ITEMS, sink_at.pos, Some(direction(sink_at.face)))
    else {
        return;
    };
    let slots = slots_of(host, &source);
    let target = slots_of(host, &destination);
    let plans = label.plans_where(&slots, &target, &|item, tag| item_in_tag(&*host, item, tag));
    for plan in plans {
        let Some(item) = item_key(&*host, &plan.item) else {
            continue;
        };
        let components = plan.components.clone();
        let complete = host
            .transaction(|host, tx| {
                let moved = move_resources(
                    host,
                    &source,
                    &destination,
                    |held| {
                        held.item() == item
                            && (components.is_none()
                                || component_token(held.as_stack()) == components)
                    },
                    plan.amount,
                    tx,
                )
                .map_err(|_| ())?;
                // `exact_count` is all-or-nothing per operation: a short insert is
                // rolled back with the extraction it came from, so the source keeps
                // every item - and the next candidate may still fit, as upstream
                // keeps walking the source's slots after a refused exact insert.
                if label.move_is_complete(plan.amount, moved) {
                    Ok(())
                } else {
                    Err(())
                }
            })
            .is_ok();
        if complete {
            break;
        }
    }
}

/// A fluid label's activation (`FluidFilter.work`): the same pair of blocks and the same
/// one-transaction move as the item path, through the `horizon:fluids` capability and in
/// millibuckets.
fn move_fluid_once(
    host: &mut dyn ServerHost,
    level: LevelRef,
    source_at: runtime::Endpoint,
    sink_at: runtime::Endpoint,
    label: &LabelConfig,
) {
    let Some(source) = level.capability(
        host,
        &FLUIDS,
        source_at.pos,
        Some(direction(source_at.face)),
    ) else {
        return;
    };
    let Some(destination) =
        level.capability(host, &FLUIDS, sink_at.pos, Some(direction(sink_at.face)))
    else {
        return;
    };
    let slots = fluid_slots_of(host, &source);
    let target = fluid_slots_of(host, &destination);
    let plans = label.plans_where(&slots, &target, &|fluid, tag| {
        fluid_in_tag(&*host, fluid, tag)
    });
    for plan in plans {
        let Some(fluid) = fluid_key(&*host, &plan.item) else {
            continue;
        };
        let complete = host
            .transaction(|host, tx| {
                let moved = move_resources(
                    host,
                    &source,
                    &destination,
                    |held: &FluidResource| held.fluid().key() == Some(fluid),
                    plan.amount,
                    tx,
                )
                .map_err(|_| ())?;
                // The same all-or-nothing rule as the item path: an exact fluid
                // move that comes back short is rolled back whole, and the next
                // candidate is tried.
                if label.move_is_complete(plan.amount, moved) {
                    Ok(())
                } else {
                    Err(())
                }
            })
            .is_ok();
        if complete {
            break;
        }
    }
}

/// A source handler's filled slots as the runtime reads them (`native_container_slots`).
///
/// `can_take` is always true: the game decides whether a slot may be emptied when it is asked
/// to, and `move_resources` skips a slot that answers zero, which is the retired helper's rule.
fn slots_of(
    host: &mut dyn ServerHost,
    handler: &Capability<dyn ResourceHandler<ItemResource>>,
) -> Vec<Slot> {
    let mut slots = Vec::new();
    for index in 0..handler.size(host) {
        let Some(resource) = handler.resource(host, index) else {
            continue;
        };
        let count = handler.amount(host, index);
        if count == 0 {
            continue;
        }
        slots.push(Slot {
            item: resource.item().id(&*host),
            count,
            can_take: true,
            components: component_token(resource.as_stack()),
        });
    }
    slots
}

/// A fluid source handler's filled tanks as the runtime reads them, in millibuckets.
fn fluid_slots_of(
    host: &mut dyn ServerHost,
    handler: &Capability<dyn ResourceHandler<FluidResource>>,
) -> Vec<Slot> {
    let mut slots = Vec::new();
    for index in 0..handler.size(host) {
        let Some(resource) = handler.resource(host, index) else {
            continue;
        };
        let count = handler.amount(host, index);
        if count == 0 {
            continue;
        }
        let Some(fluid) = resource.fluid().key() else {
            continue;
        };
        slots.push(Slot {
            item: fluid.id(&*host),
            count,
            can_take: true,
            components: None,
        });
    }
    slots
}

/// The total a destination holds of its resource, for `/transfer_labels info`: the
/// millibuckets in its fluid tanks, or the items in its slots.
fn destination_amount(
    host: &mut dyn ServerHost,
    level: Option<LevelRef>,
    sink: runtime::Endpoint,
    fluid: bool,
) -> u32 {
    let Some(level) = level else {
        return 0;
    };
    let side = Some(direction(sink.face));
    if fluid {
        level
            .capability(host, &FLUIDS, sink.pos, side)
            .map(|handler| {
                (0..handler.size(host)).fold(0_u32, |total, index| {
                    total.saturating_add(handler.amount(host, index))
                })
            })
            .unwrap_or(0)
    } else {
        level
            .capability(host, &ITEMS, sink.pos, side)
            .map(|handler| {
                (0..handler.size(host)).fold(0_u32, |total, index| {
                    total.saturating_add(handler.amount(host, index))
                })
            })
            .unwrap_or(0)
    }
}

/// A face as the container helpers take it.
fn direction(face: Face) -> Direction {
    match face {
        Face::Down => Direction::Down,
        Face::Up => Direction::Up,
        Face::North => Direction::North,
        Face::South => Direction::South,
        Face::West => Direction::West,
        Face::East => Direction::East,
    }
}

/// The face a click's normal names.
fn face_of(normal: [i32; 3]) -> Option<Face> {
    Face::ALL.into_iter().find(|face| face.offset() == normal)
}

// ---------------------------------------------------------------------------
// Attaching and removing (`TransferLabelItem.useOn`, `LabelBlock.remove`)
// ---------------------------------------------------------------------------

/// A label was placed with a label item in hand: it sticks to that block face, moves items
/// the way that item's flow says, and one item is used up. Returns whether the click was
/// the mod's, so the caller cancels it.
fn attach(host: &mut dyn ServerHost, click: &BlockClick<'_>, open: &Mutex<Vec<OpenMenu>>) -> bool {
    let Some(player) = host.player(click.player) else {
        return false;
    };
    let Some(stack) = click.stack else {
        return false;
    };
    let held = stack.item().id(&*host);
    let Some(face) = face_of(click.hit.face) else {
        return false;
    };
    let key = LabelKey {
        pos: click.pos,
        face,
    };
    let mut store = read_labels(host);
    if store.get(&key).is_some() {
        // Upstream opens the label's container menu when it is right-clicked with a
        // label or the accessor in hand; it never replaces the label.
        if is_label_item(&held) || held == ACCESSOR_ITEM {
            open_label_menu(host, player, key, store.get(&key).cloned(), open);
            return true;
        }
        return false;
    }
    let Some(flow) = LabelFlow::of_item(&held) else {
        return false;
    };
    store.insert(key, LabelConfig::of(flow));
    if !write_labels(host, &store) {
        return false;
    }
    if !consume_one(host, player, click.hand) {
        // Nothing was taken out of the hand, so the label must not stay: upstream's item is
        // only used up when the player had one.
        store.remove(&key);
        write_labels(host, &store);
        return false;
    }
    tell(
        host,
        player,
        format!(
            "Transfer label attached to the {} face of {}, {}, {} (it {}).",
            face.name(),
            key.pos[0],
            key.pos[1],
            key.pos[2],
            match flow {
                LabelFlow::Extract => "takes items out of that block",
                LabelFlow::Insert => "puts items into that block",
                LabelFlow::FluidExtract => "takes fluids out of that block",
                LabelFlow::FluidInsert => "puts fluids into that block",
            }
        ),
    );
    true
}

/// One label item out of the hand that clicked (`ItemStack.consume(1, player)`); false when the
/// hand holds nothing to take, so the caller puts the label back.
fn consume_one(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) -> bool {
    let Some(living) = host.living(player.entity()) else {
        return false;
    };
    let Some(stack) = living.hand_item(&*host, hand) else {
        return false;
    };
    let left = if stack.count() > 1 {
        let mut stack = stack;
        if stack.set_count(stack.count() - 1).is_err() {
            return false;
        }
        Some(stack)
    } else {
        None
    };
    matches!(living.set_hand_item(host, hand, left), Ok(true))
}

/// A label was hit with a label item in hand: it comes off, with the copies its amount and
/// speed upgrades stood for, as the item it was attached with. Returns whether the click was
/// the mod's.
fn remove_clicked(host: &mut dyn ServerHost, pos: [i32; 3], face: [i32; 3]) -> bool {
    let Some(player) = host.players().acting_player() else {
        return false;
    };
    let Some(living) = host.living(player.entity()) else {
        return false;
    };
    let Some(held) = living.hand_item(&*host, Hand::Main) else {
        return false;
    };
    if LabelFlow::of_item(&held.item().id(&*host)).is_none() {
        return false;
    }
    let Some(face) = face_of(face) else {
        return false;
    };
    let key = LabelKey { pos, face };
    let mut store = read_labels(host);
    let Some(label) = store.remove(&key) else {
        return false;
    };
    if !write_labels(host, &store) {
        return false;
    }
    let back = label.refund_items();
    let given = give_labels(host, player, label.refund_item(), back);
    tell(
        host,
        player,
        format!(
            "Transfer label removed from the {} face of {}, {}, {} ({given} of {back} returned).",
            face.name(),
            key.pos[0],
            key.pos[1],
            key.pos[2]
        ),
    );
    true
}

/// Gives up to `count` items of `item` to `player`, one stack at a time, and answers how many
/// went out. The retired helper gave only what fitted and left the rest nowhere; `/give`'s own
/// path throws what does not fit, which is what a removal now does.
fn give_labels(host: &mut dyn ServerHost, player: PlayerRef, item: &str, count: u32) -> u32 {
    let Some(key) = item_key(&*host, item) else {
        return 0;
    };
    let per_stack = host
        .max_stack_size(key)
        .unwrap_or(FALLBACK_MAX_STACK)
        .max(1);
    let mut given = 0;
    for size in stack_chunks(count.min(MAX_GIVEN), per_stack) {
        let Some(stack) = ItemStack::new(key, size) else {
            break;
        };
        if player.give_stack(host, stack).is_err() {
            break;
        }
        given += size;
    }
    given
}

/// The stacks `count` items are handed back in, none larger than `per_stack`.
fn stack_chunks(count: u32, per_stack: u32) -> Vec<u32> {
    let per_stack = per_stack.max(1);
    let mut sizes = Vec::new();
    let mut left = count;
    while left > 0 {
        let size = left.min(per_stack);
        sizes.push(size);
        left -= size;
    }
    sizes
}

/// Throws a stack the menu took out into the world (`Player.drop`, as the drop key does).
/// A refused toss goes back to the player instead, so a click never loses an item.
fn toss(host: &mut dyn ServerHost, player: PlayerRef, stack: &Stack) {
    let Some(thrown) = with_components(host, stack) else {
        return;
    };
    match player.drop_stack(host, thrown.clone(), true) {
        Ok(None) => {}
        Ok(Some(left)) => {
            let _ = player.give_stack(host, left);
        }
        Err(_) => {
            let _ = player.give_stack(host, thrown);
        }
    }
}

// ---------------------------------------------------------------------------
// The label's menu (`native_open_menu` + `native_menu_clicked`)
// ---------------------------------------------------------------------------

/// The label a menu window this mod opened is for, if it is still one of ours.
fn open_menu(open: &Mutex<Vec<OpenMenu>>, uuid: u128, window: i32) -> Option<OpenMenu> {
    let menus = open.lock().ok()?;
    menus
        .iter()
        .find(|menu| menu.uuid == uuid && menu.window == window)
        .cloned()
}

/// Keeps the quick-craft drag a click left behind, so the next phase of the same
/// drag (or the end that applies it) sees it; a closed menu no longer matches.
fn set_drag(open: &Mutex<Vec<OpenMenu>>, uuid: u128, window: i32, drag: Option<Drag>) {
    if let Ok(mut menus) = open.lock()
        && let Some(menu) = menus
            .iter_mut()
            .find(|menu| menu.uuid == uuid && menu.window == window)
    {
        menu.drag = drag;
    }
}

/// Closes the menus whose label is gone (its block was broken or replaced while the
/// player had the menu open). The uuids are collected before closing: `close_menu`
/// tells the mods, and `menu_closed` takes the same lock.
fn close_lost_menus(open: &Mutex<Vec<OpenMenu>>, host: &mut dyn ServerHost, store: &LabelStore) {
    let lost: Vec<u128> = {
        let Ok(menus) = open.lock() else {
            return;
        };
        menus
            .iter()
            .filter(|menu| store.get(&menu.key).is_none())
            .map(|menu| menu.uuid)
            .collect()
    };
    for uuid in lost {
        host.close_menu(uuid);
    }
}

/// Opens the label's menu for `player` and remembers the window the game gave it.
/// Returns whether a menu was opened.
fn open_label_menu(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    key: LabelKey,
    label: Option<LabelConfig>,
    open: &Mutex<Vec<OpenMenu>>,
) -> bool {
    let Some(label) = label else {
        return false;
    };
    let Some(menu) = label_menu_key(&*host) else {
        tell(
            host,
            player,
            "The transfer label's menu type is not registered.",
        );
        return false;
    };
    let title = Text::literal(menu_title(key));
    let extra = key.text().into_bytes();
    match player.open_mod_menu(
        host,
        menu,
        title,
        extra,
        Some(key.pos),
        MenuReplace::CloseFirst,
    ) {
        Ok(Some(window)) => {
            if let Ok(mut menus) = open.lock() {
                menus.retain(|menu| menu.uuid != player.uuid());
                menus.push(OpenMenu {
                    uuid: player.uuid(),
                    window,
                    key,
                    drag: None,
                });
            }
            back_filter_slot(host, player, window, &label);
            write_menu_view(host, player, window, &label);
            true
        }
        _ => {
            tell(
                host,
                player,
                "The transfer label's menu could not be opened.",
            );
            false
        }
    }
}

/// The menu type of the label's menu in the built-in registry: the port's own
/// content menu, by its id.
fn label_menu_key(host: &dyn mod_api::Host) -> Option<MenuKey> {
    host.menu_keys()
        .into_iter()
        .find(|&menu| menu.id(host) == LABEL_MENU_ID)
}

/// The hand that holds a label (or the accessor), which is the item the menu's
/// backed slot resolves through; the main hand first, as a click uses it.
fn label_hand(host: &mut dyn ServerHost, player: PlayerRef) -> Option<Hand> {
    let living = host.living(player.entity())?;
    for hand in [Hand::Main, Hand::Off] {
        let Some(stack) = living.hand_item(&*host, hand) else {
            continue;
        };
        let id = stack.item().id(&*host);
        if is_label_item(&id) || id == ACCESSOR_ITEM {
            return Some(hand);
        }
    }
    None
}

/// Backs the filter grid with the label's own storage when the player holds the
/// item the backing resolves through and the label moves items. A refused
/// backing leaves the menu as it was (the slots stay the mod's own).
fn back_filter_slot(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    window: i32,
    label: &LabelConfig,
) {
    if label.flow.is_fluid() {
        return;
    }
    let Some(hand) = label_hand(host, player) else {
        return;
    };
    let places = (0..FILTER_SLOTS)
        .map(|slot| MenuSlotPlace::HeldItem { hand, slot })
        .collect();
    let _ = player.back_mod_menu_slots(host, window, places);
}

/// Writes the slots the menu does not back from the label: the filter grid only
/// for a fluid label (an item label's grid is its storage), the two buttons and
/// the upgrade slots (the player's inventory is the game's own).
fn write_menu_view(host: &mut dyn ServerHost, player: PlayerRef, window: i32, label: &LabelConfig) {
    let items = menu_view(host, label);
    let mut stacks: Vec<Option<Stack>> = Vec::with_capacity(items.len());
    for stack in &items {
        stacks.push(stack.as_ref().map(|stack| menu_stack(&*host, stack)));
    }
    let grid_is_backed = !label.flow.is_fluid();
    let _: Result<(), ()> = host.transaction(|host, tx| {
        let menu = host.menu(player.uuid(), window).ok_or(())?;
        for (index, stack) in stacks.iter().enumerate() {
            if grid_is_backed && index < FILTER_SLOTS {
                continue;
            }
            set_menu_slot(host, tx, menu, index, stack)?;
        }
        Ok(())
    });
}

// ---------------------------------------------------------------------------
// The menu's own type: its screen and the storage behind its backed slot
// ---------------------------------------------------------------------------

/// The label menu's screen: a blockless content menu is shown through the
/// `menu_screen` part (a `Screen::Mod` screen cannot carry a menu, and the
/// client asks this function for a blockless menu's layout), with the same
/// 6-row grid the retired chest menu drew.
struct LabelMenuPart;

#[mod_api::horizon_part]
impl MenuPart for LabelMenuPart {
    fn menu_screen(
        &self,
        _host: &dyn ClientHost,
        event: &mut MenuScreenEvent<'_>,
    ) -> Option<Screen> {
        (event.menu == LABEL_MENU_ID).then(label_screen)
    }
}

/// The label menu's layout: the 6-row grid, then the player's inventory where a
/// 6-row chest puts it.
fn label_screen() -> Screen {
    Screen {
        width: 176.0,
        height: 222.0,
        slots: (0..MENU_SLOTS)
            .map(|index| {
                let column = (index % 9) as f32;
                let row = (index / 9) as f32;
                Some([8.0 + column * 18.0, 18.0 + row * 18.0])
            })
            .collect(),
        inventory_y: 140.0,
        inventory_x: 8.0,
        ..Screen::default()
    }
}

/// One filter slot of an open label menu, backed into the menu with
/// `player_back_mod_menu_slots`: the game reads and writes the slot through this
/// storage (the label's saved entry) instead of handing the click to the mod.
struct FilterStorage {
    key: LabelKey,
}

impl FilterStorage {
    /// The stack the slot holds, as the menu shows it.
    fn stack(&self, host: &mut dyn ServerHost, index: usize) -> Option<ItemStack> {
        let label = read_labels(host).get(&self.key)?.clone();
        let entry = label.entries.get(index)?.as_ref()?;
        let mut stack = plain_stack(host, &entry.item, entry.count.max(1))?;
        if let Some(components) = &entry.components {
            let _ = stack.set_components(token_patch(components));
        }
        Some(stack)
    }

    /// Saves `entry` as index `index` of the label; false where the label is gone.
    fn write(&self, host: &mut dyn ServerHost, index: usize, entry: Option<FilterEntry>) -> bool {
        let mut store = read_labels(host);
        let Some(mut label) = store.get(&self.key).cloned() else {
            return false;
        };
        let Some(slot) = label.entries.get_mut(index) else {
            return false;
        };
        *slot = entry;
        store.insert(self.key, label);
        write_labels(host, &store)
    }
}

impl ResourceHandler<ItemResource> for FilterStorage {
    fn size(&self, _host: &mut dyn ServerHost) -> usize {
        FILTER_SLOTS
    }
    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<ItemResource> {
        self.stack(host, index)
            .map(|stack| ItemResource::of(&stack))
    }
    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        read_labels(host)
            .get(&self.key)
            .and_then(|label| label.entries.get(index).cloned().flatten())
            .map_or(0, |entry| entry.count)
    }
    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &ItemResource) -> u32 {
        if index >= FILTER_SLOTS {
            return 0;
        }
        stack_limit(host.max_stack_size(resource.item()))
    }
    fn is_valid(&self, _host: &mut dyn ServerHost, index: usize, _resource: &ItemResource) -> bool {
        index < FILTER_SLOTS
    }
    fn insert(
        &self,
        host: &mut dyn ServerHost,
        _tx: &Transaction,
        index: usize,
        resource: &ItemResource,
        amount: u32,
    ) -> u32 {
        if index >= FILTER_SLOTS {
            return 0;
        }
        let item = resource.item().id(&*host);
        let components = component_token(resource.as_stack());
        let max = stack_limit(host.max_stack_size(resource.item()));
        let Some(label) = read_labels(host).get(&self.key).cloned() else {
            return 0;
        };
        if label.flow.is_fluid() {
            // A fluid entry names a fluid, not an item: the bucket that holds it
            // is no entry the filter matches, so the slot refuses it.
            return 0;
        }
        let held = label.entries.get(index).cloned().flatten();
        let inserted = filter_slot_insert(held.as_ref(), &item, components.as_deref(), amount, max);
        let Some((mut next, went)) = inserted else {
            return 0;
        };
        if next.tag.is_none() {
            next.tag = item_first_tag(&*host, &item);
        }
        if self.write(host, index, Some(next)) {
            went
        } else {
            0
        }
    }
    fn extract(
        &self,
        host: &mut dyn ServerHost,
        _tx: &Transaction,
        index: usize,
        resource: &ItemResource,
        amount: u32,
    ) -> u32 {
        if index >= FILTER_SLOTS {
            return 0;
        }
        let item = resource.item().id(&*host);
        let components = component_token(resource.as_stack());
        let held = read_labels(host)
            .get(&self.key)
            .and_then(|label| label.entries.get(index).cloned().flatten());
        let taken = filter_slot_extract(held.as_ref(), &item, components.as_deref(), amount);
        let Some((left, came)) = taken else {
            return 0;
        };
        if self.write(host, index, left) {
            came
        } else {
            0
        }
    }
}

/// What the menu shows of `label`: the filter grid, the two buttons and the two
/// upgrade slots (as many label items as were paid for).
fn menu_view(host: &mut dyn ServerHost, label: &LabelConfig) -> Vec<Option<ItemStack>> {
    let mut items = vec![None; MENU_SLOTS];
    for (index, entry) in label.entries.iter().enumerate() {
        let Some(entry) = entry else {
            continue;
        };
        // A fluid entry names a fluid, which is no item: draw the bucket that
        // holds it (`Fluid.getBucket`), as upstream draws the fluid icon.
        let bucket = if label.flow.is_fluid() {
            host.fluid_bucket(&entry.item).map(|key| key.id(&*host))
        } else {
            None
        };
        let Some((item, count)) = entry.display(label.flow, bucket.as_deref()) else {
            continue;
        };
        items[index] = plain_stack(host, item, count);
        if let Some(stack) = items[index].as_mut()
            && let Some(components) = &entry.components
        {
            let _ = stack.set_components(token_patch(components));
        }
    }
    let (whitelist_item, whitelist_name) = match label.mode {
        FilterMode::Whitelist => ("minecraft:lime_dye", "Filter: whitelist"),
        FilterMode::Blacklist => ("minecraft:black_dye", "Filter: blacklist"),
    };
    items[MENU_WHITELIST_SLOT] = named_stack(host, whitelist_item, whitelist_name, 1);
    items[MENU_KIND_SLOT] = named_stack(
        host,
        "minecraft:comparator",
        &format!("Filter kind: {}", label.kind.name()),
        1,
    );
    // The upgrade slots hold plain copies of the label item, as upstream's do:
    // the pin's drag collection compares a carried stack's item *and*
    // components against the slot's stack (`quick_replace`), so a custom
    // display name here would refuse every drag of the plain item the player
    // carries. The count is the paid count; `info` reports it.
    if label.paid_amount > 0 {
        items[MENU_AMOUNT_SLOT] = plain_stack(host, label.refund_item(), label.paid_amount);
    }
    if label.paid_speed > 0 {
        items[MENU_SPEED_SLOT] = plain_stack(host, label.refund_item(), label.paid_speed);
    }
    items
}

/// Rewrites the player's open label menu from the label after a command edited it:
/// the command and the menu are two routes to one state, so the slots follow the
/// command instead of keeping the snapshot they were opened with. The backed slot
/// is backed again (a storage changed by a command is mirrored at the next
/// backing, not by itself).
fn refresh_open_menu(host: &mut dyn ServerHost, open: &Mutex<Vec<OpenMenu>>, player: PlayerRef) {
    let Some(menu) = open.lock().ok().and_then(|menus| {
        menus
            .iter()
            .find(|menu| menu.uuid == player.uuid())
            .cloned()
    }) else {
        return;
    };
    let store = read_labels(host);
    let Some(label) = store.get(&menu.key) else {
        return;
    };
    back_filter_slot(host, player, menu.window, label);
    write_menu_view(host, player, menu.window, label);
}

/// A plain stack of `item`, or `None` for an id this game does not have.
fn plain_stack(host: &mut dyn ServerHost, item: &str, count: u32) -> Option<ItemStack> {
    ItemStack::new(item_key(&*host, item)?, count)
}

/// A `count`-item stack named `name`, as the buttons and the upgrade slots show themselves.
fn named_stack(host: &mut dyn ServerHost, item: &str, name: &str, count: u32) -> Option<ItemStack> {
    let mut stack = plain_stack(host, item, count)?;
    stack
        .set_display(&*host, Some(&Text::literal(name.to_owned())), &[])
        .ok()?;
    Some(stack)
}

/// A game stack as the click rules read it.
fn menu_stack(host: &dyn mod_api::Host, stack: &ItemStack) -> Stack {
    Stack {
        item: stack.item().id(host),
        count: stack.count(),
        components: component_token(stack),
    }
}

/// The fluid a stack at `place` holds, through the game's item-fluid capability
/// (the capability `FluidFilter.setFilter(ItemStack)` reads): the fluid's id and
/// its millibuckets. `None` for an empty place or a stack that holds no fluid,
/// such as an empty bucket or a block.
fn fluid_of(host: &mut dyn ServerHost, place: &ItemPlace) -> Option<(String, u32)> {
    let handler = place.capability(host, &ITEM_FLUIDS)?;
    let fluid = handler.resource(host, 0)?;
    let amount = handler.amount(host, 0);
    let id = fluid.fluid().key()?.id(&*host);
    (amount > 0).then_some((id, amount))
}

/// The fluid the cursor's stack holds, through the game's item-fluid capability
/// at the player's cursor (the capability `FluidFilter.setFilter(ItemStack)`
/// reads): the fluid's id and its millibuckets. `None` for an empty cursor or a
/// stack that holds no fluid, such as an empty bucket or a block.
fn fluid_held(
    host: &mut dyn ServerHost,
    menu: MenuRef,
    cursor: &Option<Stack>,
) -> Option<(String, u32)> {
    cursor.as_ref()?;
    fluid_of(host, &ItemPlace::PlayerCursor { menu })
}

/// A stack's components (and damage) as one opaque token: the hex of the patch's
/// network NBT with the damage stored as `minecraft:damage`, or the empty token
/// when the patch is empty. Every stack has one, so a filter entry made from a
/// stack names exactly that stack; equal tokens exactly when the game's
/// `is_stackable_with` holds. The runtime only ever compares them.
fn component_token_parts(damage: u32, patch: Option<&Compound>) -> Option<String> {
    let mut patch = patch.cloned().unwrap_or_default();
    if damage > 0 {
        patch.insert("minecraft:damage".into(), Tag::Int(damage as i32));
    }
    if patch.is_empty() {
        return Some(String::new());
    }
    let bytes = Tag::Compound(patch).to_network_bytes().ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The component patch `token` stands for, damage included as `minecraft:damage`
/// (what [`ItemStack::set_components`] normalizes back into the stack's damage).
/// The empty token is the empty patch; an unreadable one is the empty patch too,
/// never a guess.
fn token_patch(token: &str) -> Compound {
    if token.is_empty() {
        return Compound::new();
    }
    let bytes: Option<Vec<u8>> = (0..token.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(token.get(at..at + 2)?, 16).ok())
        .collect();
    let Some(bytes) = bytes else {
        return Compound::new();
    };
    match Tag::from_network_bytes(&bytes, None) {
        Ok((Tag::Compound(patch), _)) => patch,
        _ => Compound::new(),
    }
}

/// [`component_token_parts`] for a game stack.
fn component_token(stack: &ItemStack) -> Option<String> {
    component_token_parts(stack.damage(), stack.components().map(|held| held.as_nbt()))
}

/// A stack of `item` with `components` (if any) as a real game stack.
fn with_components(host: &mut dyn ServerHost, stack: &Stack) -> Option<ItemStack> {
    let key = item_key(&*host, &stack.item)?;
    let mut built = ItemStack::new(key, stack.count)?;
    if let Some(components) = &stack.components {
        built.set_components(token_patch(components)).ok()?;
    }
    Some(built)
}

/// The limit a stack of one item takes in a menu slot: the game's answer, or vanilla's
/// 64 when it has none, and never zero (a zero limit would refuse every write).
fn stack_limit(answer: Option<u32>) -> u32 {
    answer.unwrap_or(FALLBACK_MAX_STACK).max(1)
}

/// Writes one menu slot in `tx`.
fn set_menu_slot(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    menu: MenuRef,
    index: usize,
    stack: &Option<Stack>,
) -> Result<(), ()> {
    set_place(host, tx, &ItemPlace::MenuSlot { menu, slot: index }, stack)
}

/// Makes `place` hold exactly `stack` in `tx`: takes what is there, then puts the new
/// stack in. Any shortfall aborts the transaction, so a click changes all or nothing.
fn set_place(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    place: &ItemPlace,
    stack: &Option<Stack>,
) -> Result<(), ()> {
    if let Some(old) = place.stack(host) {
        let resource = ItemResource::of(&old);
        let moved = place.extract(host, tx, &resource, old.count());
        if moved != old.count() {
            return Err(());
        }
    }
    let Some(stack) = stack else {
        return Ok(());
    };
    let new = with_components(host, stack).ok_or(())?;
    let moved = place.insert(host, tx, &ItemResource::of(&new), stack.count);
    if moved != stack.count {
        return Err(());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// `/transfer_labels …`
// ---------------------------------------------------------------------------

/// The words a parsed invocation stands for: its literal path, then every resolved argument in
/// parse order, with a block position spread back over the three words the runtime's grammar
/// reads it as.
fn words_of(invocation: &CommandInvocation) -> Vec<String> {
    let mut words = invocation.literals.clone();
    words.extend(argument_words(&invocation.arguments));
    words
}

/// The words the arguments were typed as, in parse order; empty for a kind this port's usages
/// never declare, so an unexpected invocation is refused rather than misread.
fn argument_words(arguments: &[mod_api::CommandArgument]) -> Vec<String> {
    let mut words = Vec::new();
    for argument in arguments {
        match &argument.value {
            CommandArgumentValue::String(text) => words.push(text.clone()),
            CommandArgumentValue::Integer(number) => words.push(number.to_string()),
            CommandArgumentValue::Number(number) => words.push(number.to_string()),
            CommandArgumentValue::BlockPos([x, y, z]) => {
                words.push(x.to_string());
                words.push(y.to_string());
                words.push(z.to_string());
            }
            // `#[non_exhaustive]`: a kind this port does not declare is no word at all.
            _ => return Vec::new(),
        }
    }
    words
}

/// Runs one parsed `/transfer_labels …`.
fn run_command(host: &mut dyn ServerHost, player: PlayerRef, command: Command) {
    match command {
        Command::List { page } => list(host, player, page),
        Command::Info { key } => info(host, player, key),
        Command::Remove { key } => remove_by_command(host, player, key),
        Command::Filter { key, mode } => edit(host, player, key, |label| label.mode = mode),
        Command::Kind { key, kind } => edit(host, player, key, |label| label.kind = kind),
        Command::Entry {
            key,
            slot,
            item,
            count,
        } => edit(host, player, key, |label| {
            label.entries[slot] = Some(FilterEntry {
                item,
                count,
                components: None,
                tag: None,
            });
        }),
        Command::Clear { key, slot } => edit(host, player, key, |label| label.entries[slot] = None),
        Command::Step { key, slot, by } => edit(host, player, key, |label| {
            label.step_entry(slot, by);
        }),
        Command::Amount { key, amount } => {
            edit(host, player, key, |label| label.set_amount(amount))
        }
        Command::Speed { key, speed } => edit(host, player, key, |label| label.set_speed(speed)),
    }
}

/// Changes one label and prints what it now is; a label that is not there is said so.
fn edit(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    key: LabelKey,
    change: impl FnOnce(&mut LabelConfig),
) {
    if !may_change_label(host, player, key) {
        tell(host, player, out_of_reach(key));
        return;
    }
    let mut store = read_labels(host);
    let Some(label) = store.get_mut(&key) else {
        tell(host, player, missing(key));
        return;
    };
    change(label);
    let line = describe(&key, label);
    if write_labels(host, &store) {
        tell(host, player, line);
    }
}

/// Takes a label off and hands its items back, without touching the block.
fn remove_by_command(host: &mut dyn ServerHost, player: PlayerRef, key: LabelKey) {
    if !may_change_label(host, player, key) {
        tell(host, player, out_of_reach(key));
        return;
    }
    let mut store = read_labels(host);
    let Some(label) = store.remove(&key) else {
        tell(host, player, missing(key));
        return;
    };
    let back = label.refund_items();
    let given = give_labels(host, player, label.refund_item(), back);
    if write_labels(host, &store) {
        tell(
            host,
            player,
            format!(
                "Transfer label at {} removed ({given} of {back} label items returned).",
                key.text()
            ),
        );
    }
}

/// One page of the level's labels, at most `LIST_PAGE_SIZE` lines, so a level with any
/// number of labels never floods the chat. A page past the end says so instead of printing.
fn list(host: &mut dyn ServerHost, player: PlayerRef, page: usize) {
    let store = read_labels(host);
    if store.is_empty() {
        tell(host, player, "No transfer labels in this level.");
        return;
    }
    let total = store.len();
    let pages = total.div_ceil(LIST_PAGE_SIZE).max(1);
    let (start, end) = list_page(total, page);
    tell(
        host,
        player,
        format!(
            "{total} transfer labels in this level (page {} of {pages}).",
            page.saturating_add(1).min(pages)
        ),
    );
    if start == end {
        return;
    }
    let keys: Vec<LabelKey> = store.keys().copied().collect();
    for key in &keys[start..end] {
        if let Some(label) = store.get(key) {
            tell(host, player, describe(key, label));
        }
    }
}

/// One label's fields, plus the level's game time and what its destination holds, so a harness
/// can compare what moved with the ticks that passed. The destination is the label's own block
/// for an insert label, so it is read from the flow's endpoints, never assumed.
fn info(host: &mut dyn ServerHost, player: PlayerRef, key: LabelKey) {
    let store = read_labels(host);
    let Some(label) = store.get(&key).cloned() else {
        tell(host, player, missing(key));
        return;
    };
    let level = player.level(&*host);
    let ticks = level
        .and_then(|level| level.game_time(&*host))
        .unwrap_or(-1);
    let (_, sink) = key.endpoints(label.flow);
    let dest = destination_amount(host, level, sink, label.flow.is_fluid());
    tell(
        host,
        player,
        format!("{} ticks={ticks} dest={dest}", describe(&key, &label)),
    );
}

/// The access rule every label mutation shares: the player stands within block reach of the
/// labelled block and is allowed to build there, so a label is not another player's to move,
/// reconfigure or take with its refund from across the level. The click paths already carry
/// these rules; the commands must ask them too.
fn may_change_label(host: &mut dyn ServerHost, player: PlayerRef, key: LabelKey) -> bool {
    if player.is_spectator(&*host) == Some(true) || player.may_build(&*host) == Some(false) {
        return false;
    }
    let Some(eye) = player.entity().eye_position(&*host) else {
        return false;
    };
    let reach = host
        .living(player.entity())
        .and_then(|living| living.attribute_value(&*host, "minecraft:block_interaction_range"))
        .unwrap_or(REACH_FALLBACK);
    within_reach(eye, key.pos, reach)
}

/// The line a refused mutation prints.
fn out_of_reach(key: LabelKey) -> String {
    format!(
        "You are not within reach of the transfer label at {}, {}, {}.",
        key.pos[0], key.pos[1], key.pos[2]
    )
}

/// The line a command repeats for a label that is not there.
fn missing(key: LabelKey) -> String {
    format!(
        "No transfer label on the {} face of {}, {}, {}.",
        key.face.name(),
        key.pos[0],
        key.pos[1],
        key.pos[2]
    )
}

/// One label, as `/transfer_labels list|info` prints it. The fields are what the e2e asserts on,
/// so they stay `key=value`.
fn describe(key: &LabelKey, label: &LabelConfig) -> String {
    let entries: Vec<String> = label
        .entries
        .iter()
        .enumerate()
        .filter_map(|(slot, entry)| {
            entry.as_ref().map(|entry| match &entry.tag {
                // The tag extra is part of the entry even when the entry's name
                // is a fluid: show it, since this port has no GUI to scroll it.
                Some(tag) => format!("slot{slot}={},{}@{tag}", entry.item, entry.count),
                None => format!("slot{slot}={},{}", entry.item, entry.count),
            })
        })
        .collect();
    format!(
        "label {} at {},{},{} flow={} mode={} type={} amount={} speed={} interval={} per_op={} entries={}{}",
        key.face.name(),
        key.pos[0],
        key.pos[1],
        key.pos[2],
        label.flow.name(),
        label.mode.name(),
        label.kind.name(),
        label.amount_upgrades,
        label.speed_upgrades,
        label.interval_ticks(),
        label.default_budget(),
        entries.len(),
        if entries.is_empty() {
            String::new()
        } else {
            format!(" [{}]", entries.join(" "))
        }
    )
}

// ---------------------------------------------------------------------------
// The host's own conversions
// ---------------------------------------------------------------------------

/// Sends one chat line to `player`, ignoring a write the game refuses: a message is feedback,
/// never the operation itself.
fn tell(host: &mut dyn ServerHost, player: PlayerRef, line: impl Into<String>) {
    let _ = player.tell(host, Text::literal(line.into()));
}

/// The process-local key of `id`, or `None` for an id this game does not have.
fn item_key(host: &dyn mod_api::Host, id: &str) -> Option<ItemKey> {
    let id = Identifier::parse(id).ok()?;
    host.item_key(&id)
}

/// Whether `item` is a member of the item tag `tag`, as the game's merged tags answer it.
fn item_in_tag(host: &dyn mod_api::Host, item: &str, tag: &str) -> bool {
    let Some(item) = item_key(host, item) else {
        return false;
    };
    let Some(tag) = tag_key(host, tag) else {
        return false;
    };
    tag_member(host.tags().is_in_tag(item, tag))
}

/// Whether `fluid` is a member of the fluid tag `tag`.
fn fluid_in_tag(host: &dyn mod_api::Host, fluid: &str, tag: &str) -> bool {
    tag_member(host.fluid_in_tag(fluid, tag))
}

/// The first tag of `fluid` (`FluidState.getTags()`): what upstream's
/// `FluidTagFilterExtra.initTag` keeps beside a bucket entry, so the `tag` kind
/// matches the members of one of the fluid's own tags.
fn fluid_first_tag(host: &dyn mod_api::Host, fluid: &str) -> Option<String> {
    let fluid = fluid_key(host, fluid)?;
    let first = host.tags().fluid_tags(fluid)?.into_iter().next()?;
    host.tags().name(first).map(|name| name.to_string())
}

/// The first tag of `item` (`ItemStack.getTags()`): what upstream's
/// `TagFilterExtra.initTag` keeps beside an entry made from a stack, so the
/// `tag` kind matches the members of one of the item's own tags.
fn item_first_tag(host: &dyn mod_api::Host, item: &str) -> Option<String> {
    let item = item_key(host, item)?;
    let first = host.tags().item_tags(item)?.into_iter().next()?;
    host.tags().name(first).map(|name| name.to_string())
}

/// Every tag of `id` (an item, or a fluid when `fluid`), by name, in the game's
/// order: the list a kind-button click scrolls an entry through
/// (`TagFilterExtra.nextTag`/`previousTag`). `None` while the tag service is
/// unavailable or a key has no name - never a partial list.
fn tag_names(host: &dyn mod_api::Host, fluid: bool, id: &str) -> Option<Vec<String>> {
    let tags = host.tags();
    let keys = if fluid {
        tags.fluid_tags(fluid_key(host, id)?)?
    } else {
        tags.item_tags(item_key(host, id)?)?
    };
    keys.into_iter()
        .map(|key| tags.name(key).map(|name| name.to_string()))
        .collect()
}

/// The process-local key of `tag`, or `None` for a name the runtime cannot resolve.
fn tag_key(host: &dyn mod_api::Host, tag: &str) -> Option<TagKey> {
    let id = Identifier::parse(tag).ok()?;
    host.tags().key(&id)
}

/// A tag membership answer is a member only when the game says yes: an unavailable
/// tag service (`None`) is never a match.
fn tag_member(answer: Option<bool>) -> bool {
    answer == Some(true)
}

/// The process-local key of the fluid `id`, or `None` for a fluid this game does not have.
fn fluid_key(host: &dyn mod_api::Host, id: &str) -> Option<mod_api::FluidKey> {
    host.fluid_key(id)
}

/// Whether a queued block change happened in the level `id` names: a
/// `BlockChangedEvent` carries the game's `Dimension`, and the host names a
/// `LevelRef`'s dimension key with the same `namespace:path`.
fn dimension_matches(id: Option<&str>, dimension: LevelDimension) -> bool {
    id == Some(dimension.key().id())
}

#[cfg(test)]
mod tests {
    use super::{
        Face, ICONS, component_token_parts, decode_store, describe, dimension_matches, direction,
        encode_store, face_of, member, menu_panel, stack_chunks, stack_limit, tag_member,
        token_patch,
    };
    use crate::runtime::{FilterEntry, LabelConfig, LabelFlow, LabelKey, LabelStore};
    use mod_api::{CommandArgument, CommandArgumentValue, Compound, Direction, Tag};

    #[test]
    fn every_label_flow_draws_its_own_icon() {
        let flows: Vec<LabelFlow> = ICONS.iter().map(|icon| icon.flow).collect();
        assert_eq!(
            flows,
            vec![
                LabelFlow::Extract,
                LabelFlow::Insert,
                LabelFlow::FluidExtract,
                LabelFlow::FluidInsert
            ],
            "one icon per flow, in order"
        );
        for (index, icon) in ICONS.iter().enumerate() {
            for other in &ICONS[index + 1..] {
                assert_ne!(icon.model, other.model, "two flows share a model");
                assert_ne!(icon.sprite, other.sprite, "two flows share a sprite");
            }
            assert!(
                icon.png.starts_with(b"\x89PNG"),
                "{} is not a PNG",
                icon.sprite
            );
        }
    }

    #[test]
    fn a_labels_line_says_which_way_it_moves_items() {
        let key = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let insert = describe(&key, &LabelConfig::of(LabelFlow::Insert));
        assert!(insert.contains("flow=insert"), "{insert}");
        let extract = describe(&key, &LabelConfig::default());
        assert!(extract.contains("flow=extract"), "{extract}");
    }

    #[test]
    fn a_labels_line_shows_the_tag_beside_its_entry() {
        let key = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let mut label = LabelConfig::of(LabelFlow::FluidExtract);
        label.entries[0] = Some(FilterEntry {
            item: "minecraft:lava".to_owned(),
            count: 1000,
            components: None,
            tag: Some("c:lava".to_owned()),
        });
        let line = describe(&key, &label);
        assert!(line.contains("slot0=minecraft:lava,1000@c:lava"), "{line}");
        // An entry without a tag prints exactly as it did before.
        label.entries[0] = Some(FilterEntry {
            item: "minecraft:water".to_owned(),
            count: 1000,
            components: None,
            tag: None,
        });
        let line = describe(&key, &label);
        assert!(line.contains("slot0=minecraft:water,1000]"), "{line}");
    }

    #[test]
    fn a_fluid_labels_line_names_its_flow_and_its_millibuckets() {
        let key = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let line = describe(&key, &LabelConfig::of(LabelFlow::FluidInsert));
        assert!(line.contains("flow=fluid_insert"), "{line}");
        assert!(line.contains("per_op=100"), "one unit is 100 mB: {line}");
    }

    #[test]
    fn a_block_position_spreads_back_over_three_words() {
        let arguments = [
            CommandArgument::new(
                "pos".to_owned(),
                CommandArgumentValue::BlockPos([10, 64, -3]),
            ),
            CommandArgument::new(
                "face".to_owned(),
                CommandArgumentValue::String("up".to_owned()),
            ),
            CommandArgument::new("amount".to_owned(), CommandArgumentValue::Integer(5)),
        ];
        assert_eq!(
            super::argument_words(&arguments),
            vec!["10", "64", "-3", "up", "5"],
            "the runtime's grammar reads a position as three words"
        );
    }

    #[test]
    fn an_entry_without_its_count_loses_no_word() {
        let arguments = [
            CommandArgument::new("pos".to_owned(), CommandArgumentValue::BlockPos([0, 0, 0])),
            CommandArgument::new(
                "face".to_owned(),
                CommandArgumentValue::String("north".to_owned()),
            ),
            CommandArgument::new("slot".to_owned(), CommandArgumentValue::Integer(3)),
            CommandArgument::new(
                "item".to_owned(),
                CommandArgumentValue::String("minecraft:dirt".to_owned()),
            ),
        ];
        assert_eq!(
            super::argument_words(&arguments),
            vec!["0", "0", "0", "north", "3", "minecraft:dirt"],
            "an absent optional argument is absent, not a guess"
        );
    }

    #[test]
    fn an_undeclared_argument_kind_yields_no_words() {
        let arguments = [CommandArgument::new(
            "pos".to_owned(),
            CommandArgumentValue::Boolean(true),
        )];
        assert!(
            super::argument_words(&arguments).is_empty(),
            "a kind this port never declares is refused, not misread"
        );
    }

    #[test]
    fn every_face_names_its_vector_and_its_direction() {
        for face in Face::ALL {
            assert_eq!(face_of(face.offset()), Some(face), "{}", face.name());
        }
        assert_eq!(face_of([2, 0, 0]), None, "not a face normal");
        assert_eq!(direction(Face::Up), Direction::Up);
        assert_eq!(direction(Face::West), Direction::West);
    }

    #[test]
    fn a_queued_change_names_its_own_dimension_only() {
        use mod_api::LevelDimension;
        assert!(dimension_matches(
            Some("minecraft:the_end"),
            LevelDimension::End
        ));
        assert!(!dimension_matches(
            Some("minecraft:the_end"),
            LevelDimension::Nether
        ));
        assert!(
            !dimension_matches(None, LevelDimension::End),
            "a level the host cannot name takes nothing"
        );
    }

    #[test]
    fn a_tag_answer_is_a_member_only_when_the_game_says_yes() {
        assert!(tag_member(Some(true)));
        assert!(!tag_member(Some(false)));
        assert!(
            !tag_member(None),
            "an unavailable tag service is not a match"
        );
    }

    #[test]
    fn a_removals_items_are_handed_back_in_stack_sized_pieces() {
        assert_eq!(stack_chunks(0, 64), Vec::<u32>::new());
        assert_eq!(stack_chunks(1, 64), vec![1]);
        assert_eq!(stack_chunks(64, 64), vec![64]);
        assert_eq!(
            stack_chunks(102, 64),
            vec![64, 38],
            "1 + 63 amount + 38 speed is more than one stack"
        );
        assert_eq!(
            stack_chunks(3, 1),
            vec![1, 1, 1],
            "a stack of one never overfills"
        );
    }

    #[test]
    fn a_stack_limit_is_never_zero_and_falls_back_to_64() {
        assert_eq!(stack_limit(Some(16)), 16, "a small stack keeps its limit");
        assert_eq!(stack_limit(None), 64, "an item the game cannot name is 64");
        assert_eq!(
            stack_limit(Some(0)),
            1,
            "a zero answer never refuses every write"
        );
    }

    /// `Tag::compound` always builds a compound, so the match cannot fail.
    fn compound(entries: impl IntoIterator<Item = (&'static str, Tag)>) -> Compound {
        match Tag::compound(entries) {
            Tag::Compound(compound) => compound,
            _ => unreachable!("a compound tag holds a compound"),
        }
    }

    #[test]
    fn a_compound_member_is_found_by_its_decoded_name() {
        let root = compound([(
            "labels",
            Tag::compound([("1,2,3,up", Tag::String("mode=blacklist".into()))]),
        )]);
        assert!(member(&root, "labels").is_some(), "the member is there");
        assert!(
            member(&root, "elsewhere").is_none(),
            "a name the compound does not hold is absent, not guessed"
        );
    }

    #[test]
    fn a_store_survives_the_attachment_codec() {
        let mut store = LabelStore::default();
        store.insert(
            LabelKey {
                pos: [1, 2, 3],
                face: Face::Up,
            },
            LabelConfig::default(),
        );
        let root = encode_store(&store).expect("the store encodes");
        assert_eq!(decode_store(&root).expect("and decodes"), store);
    }

    #[test]
    fn a_level_without_the_member_loads_an_empty_store() {
        let root = compound([]);
        assert_eq!(
            decode_store(&root).expect("no labels is no error"),
            LabelStore::default()
        );
    }

    #[test]
    fn a_labels_member_of_the_wrong_shape_is_a_decode_error() {
        let root = compound([("labels", Tag::Int(3))]);
        assert!(
            decode_store(&root).is_err(),
            "a number where the labels belong is not an empty store"
        );
    }

    #[test]
    fn a_component_token_round_trips_through_a_patch() {
        let patch = compound([(
            "minecraft:custom_data",
            Tag::compound([("marker", Tag::Int(1))]),
        )]);
        let token = component_token_parts(0, Some(&patch)).expect("a patch is a token");
        assert_eq!(token_patch(&token), patch, "the token decodes to its patch");
        // A plain stack carries the empty patch's token too: an entry made
        // from it must name exactly it, or the exact gather counts stacks the
        // move will not take.
        let plain = component_token_parts(0, None).expect("a plain stack is a token too");
        assert_eq!(
            token_patch(&plain),
            Compound::new(),
            "the plain token is the empty patch"
        );
        assert_ne!(plain, token, "a plain stack is not the named one");
        let damaged = component_token_parts(3, Some(&patch)).expect("damage is part of it");
        assert_ne!(token, damaged, "a damaged stack is not the fresh one");
        assert_eq!(
            member(&token_patch(&damaged), "minecraft:damage"),
            Some(&Tag::Int(3)),
            "the damage travels in the patch"
        );
        assert_eq!(
            token,
            component_token_parts(0, Some(&patch)).unwrap(),
            "the same patch is the same token"
        );
    }

    #[test]
    fn the_menu_panel_is_slot_zero_moved_back_by_vanillas_margins() {
        let boxes = vec![Some([18.0, 38.0, 16.0, 16.0]), None];
        assert_eq!(menu_panel(&boxes), Some([10.0, 20.0, 176.0, 222.0]));
        assert_eq!(menu_panel(&[]), None, "no slots, no panel");
        assert_eq!(
            menu_panel(&[None]),
            None,
            "a hidden first slot names no origin"
        );
    }
}
