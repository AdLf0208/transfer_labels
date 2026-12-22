// Transfer Labels' rules, with no game types: which two blocks a label joins,
// when it acts, how much it may move, and what its filter lets through.
//
// Every number here is the jar's: `Config.java` (`baseItemTransferAmount = 1`,
// `amountUpgrades = 63`, `speedUpgrades = 38`, `filterSlots = 20`),
// `LabelInstance.getSpeed`/`getAmount` (the 20-tick base interval) and
// `ItemFilter.calculateMaxTransferAmount` (the regulating cap of 4). See
// `FINDINGS.md` §2.

use std::collections::BTreeMap;

/// The item that pulls items out of the block it is stuck to
/// (`ItemStackExtractTransferLabelItem`).
pub const EXTRACT_LABEL_ITEM: &str = "transfer_labels:itemstack_extract_transfer_label";

/// The item that pushes items into the block it is stuck to
/// (`ItemStackInsertTransferLabelItem`).
pub const INSERT_LABEL_ITEM: &str = "transfer_labels:itemstack_insert_transfer_label";

/// The item that pulls fluids out of the block it is stuck to
/// (`FluidStackTransferLabelItem`, extract mode).
pub const FLUID_EXTRACT_LABEL_ITEM: &str = "transfer_labels:fluidstack_extract_transfer_label";

/// The item that pushes fluids into the block it is stuck to
/// (`FluidStackTransferLabelItem`, insert mode).
pub const FLUID_INSERT_LABEL_ITEM: &str = "transfer_labels:fluidstack_insert_transfer_label";

/// `Config.baseItemTransferAmount`: items moved per activation with no upgrade.
pub const BASE_ITEM_TRANSFER_AMOUNT: u32 = 1;
/// `Config.amountUpgrades`: the most amount-upgrade items a label takes.
pub const AMOUNT_UPGRADES: u32 = 63;
/// `Config.speedUpgrades`: the most speed-upgrade items a label takes.
pub const SPEED_UPGRADES: u32 = 38;
/// `Config.filterSlots`: filter entries a label has.
pub const FILTER_SLOTS: usize = 20;
/// `LabelInstance.work`'s base: the ticks between activations with no upgrade.
pub const BASE_INTERVAL_TICKS: u32 = 20;
/// `ItemFilter.calculateMaxTransferAmount`: the regulating filter's cap per
/// activation, whatever the amount upgrades say.
pub const REGULATING_CAP: u32 = 4;
/// `Config.fluidTransferMultiplier`: millibuckets a fluid label moves per unit of
/// its amount rule (`FluidFilter.work`: `amount * fluidTransferMultiplier`).
pub const FLUID_TRANSFER_MULTIPLIER: u32 = 100;

/// A block face, named as Java's `Direction` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Down,
        Face::Up,
        Face::North,
        Face::South,
        Face::West,
        Face::East,
    ];
    /// The face's lower-case name, as `/transfer_labels` spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::North => "north",
            Self::South => "south",
            Self::West => "west",
            Self::East => "east",
        }
    }
    /// The face `name` names, if it names one.
    pub fn parse(name: &str) -> Option<Face> {
        Face::ALL.into_iter().find(|face| face.name() == name)
    }
    /// Where the block across this face stands, relative to the labelled one.
    pub fn offset(self) -> [i32; 3] {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }
    /// The face looking back.
    pub fn opposite(self) -> Face {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }
}

/// `ILabelFilter.Type`: whether the filter's matches are what may move
/// (whitelist) or what may not (blacklist, upstream's default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    Whitelist,
    Blacklist,
}

impl FilterMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Whitelist => "whitelist",
            Self::Blacklist => "blacklist",
        }
    }
    pub fn parse(name: &str) -> Option<FilterMode> {
        match name {
            "whitelist" => Some(Self::Whitelist),
            "blacklist" => Some(Self::Blacklist),
            _ => None,
        }
    }
}

/// `FilterType`: how an entry decides whether it matches an item.
///
/// `tag` is carried: the entry names a tag and the game's merged tags answer
/// membership. `exact_count` is carried: the entry names an item and a number, and
/// one operation moves exactly that many, gathered across the source's slots, or
/// nothing at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterKind {
    Normal,
    Regulating,
    Mod,
    Tag,
    ExactCount,
}

impl FilterKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Regulating => "regulating",
            Self::Mod => "mod",
            Self::Tag => "tag",
            Self::ExactCount => "exact_count",
        }
    }
    pub fn parse(name: &str) -> Option<FilterKind> {
        match name {
            "normal" => Some(Self::Normal),
            "regulating" => Some(Self::Regulating),
            "mod" => Some(Self::Mod),
            "tag" => Some(Self::Tag),
            "exact_count" => Some(Self::ExactCount),
            _ => None,
        }
    }
}

/// One filter slot: the item it names, the `regulating` count for it, and the
/// components of the stack a player put there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterEntry {
    pub item: String,
    /// `Filter.extras.NumberFilterExtra`: how many of `item` the destination
    /// should hold. Only `regulating` uses it.
    pub count: u32,
    /// The component token of the stack placed in the slot (the caller's opaque
    /// text for a stack's components, equal exactly when the game calls two
    /// stacks `is_stackable_with`). An entry with one names that exact stack; an
    /// entry without one keeps the item-id rule, because the command names an id
    /// and never components.
    pub components: Option<String>,
    /// The tag a bucket entry carries beside its fluid (`FluidTagFilterExtra`):
    /// the first tag of the fluid the bucket holds, as upstream's `initTag`
    /// keeps it. Only the `tag` kind reads it; an entry without one asks the
    /// tag its own `item` names (the command's way of naming a tag).
    pub tag: Option<String>,
}

impl FilterEntry {
    /// Whether this entry names the stack `(item, components)`: the same item,
    /// and, when the entry carries a component token, the same components too.
    /// A tokenless entry matches every stack of its item (upstream's item
    /// filter compares item identity only; its fluid filter compares
    /// components).
    pub fn names(&self, item: &str, components: Option<&str>) -> bool {
        self.item == item
            && match self.components.as_deref() {
                Some(mine) => same_components(Some(mine), components),
                None => true,
            }
    }

    /// What the label's menu draws for this entry: a fluid entry draws the bucket
    /// that holds its fluid - `bucket`, the game's `Fluid.getBucket` answer as an
    /// item id - because a fluid id names no item; an item entry draws its own item
    /// and count. `None` when there is nothing to draw (a fluid with no bucket).
    pub fn display<'a>(
        &'a self,
        flow: LabelFlow,
        bucket: Option<&'a str>,
    ) -> Option<(&'a str, u32)> {
        if flow.is_fluid() {
            // One bucket, never the entry's number: that is millibuckets.
            bucket.map(|item| (item, 1))
        } else {
            Some((&self.item, self.count.clamp(1, 64)))
        }
    }
}

/// The four label items a player can attach: which way the label moves, and what it moves.
///
/// Upstream has one item class per label (`ItemStack{Extract,Insert}TransferLabelItem`,
/// `FluidStackTransferLabelItem` in its two modes); the port keeps the direction and the
/// carried resource on the label and takes them from the item that was clicked, so one
/// store and one tick serve all four.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelFlow {
    /// `itemstack_extract_transfer_label`: labelled block → the block across the face.
    Extract,
    /// `itemstack_insert_transfer_label`: the block across the face → labelled block.
    Insert,
    /// `fluidstack_extract_transfer_label`: the same pair as [`Extract`], for fluids.
    ///
    /// [`Extract`]: Self::Extract
    FluidExtract,
    /// `fluidstack_insert_transfer_label`: the same pair as [`Insert`], for fluids.
    ///
    /// [`Insert`]: Self::Insert
    FluidInsert,
}

impl LabelFlow {
    /// The flow's lower-case name, as the saved text and `/transfer_labels` spell it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Extract => "extract",
            Self::Insert => "insert",
            Self::FluidExtract => "fluid_extract",
            Self::FluidInsert => "fluid_insert",
        }
    }
    /// The flow `name` names, if it names one.
    pub fn parse(name: &str) -> Option<LabelFlow> {
        match name {
            "extract" => Some(Self::Extract),
            "insert" => Some(Self::Insert),
            "fluid_extract" => Some(Self::FluidExtract),
            "fluid_insert" => Some(Self::FluidInsert),
            _ => None,
        }
    }
    /// The item that attaches this flow.
    pub fn item_id(self) -> &'static str {
        match self {
            Self::Extract => EXTRACT_LABEL_ITEM,
            Self::Insert => INSERT_LABEL_ITEM,
            Self::FluidExtract => FLUID_EXTRACT_LABEL_ITEM,
            Self::FluidInsert => FLUID_INSERT_LABEL_ITEM,
        }
    }
    /// The flow `item` attaches, or `None` for an item that is not a label.
    pub fn of_item(item: &str) -> Option<LabelFlow> {
        [
            Self::Extract,
            Self::Insert,
            Self::FluidExtract,
            Self::FluidInsert,
        ]
        .into_iter()
        .find(|flow| flow.item_id() == item)
    }
    /// Whether this label moves fluids rather than items.
    pub fn is_fluid(self) -> bool {
        matches!(self, Self::FluidExtract | Self::FluidInsert)
    }
    /// Whether this label moves out of the block it is stuck to (the extract items).
    pub fn is_extract(self) -> bool {
        matches!(self, Self::Extract | Self::FluidExtract)
    }
}

/// One end of the pair a label joins: the block and the side it is reached through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub pos: [i32; 3],
    pub face: Face,
}

/// Everything a label carries besides where it sits: its filter and its two
/// upgrades (`LabelInstance`'s `filter`, `amountFilter`, `speedFilter`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelConfig {
    /// Which way this label moves items, from the item it was attached with.
    pub flow: LabelFlow,
    pub mode: FilterMode,
    pub kind: FilterKind,
    /// `amountFilter`'s stack count: copies of the label item put into it.
    pub amount_upgrades: u32,
    /// `speedFilter`'s stack count.
    pub speed_upgrades: u32,
    /// How many of `amount_upgrades` a player actually paid for. Only a paid upgrade is
    /// handed back when the label comes off; an upgrade the harness command set for
    /// free was never an item and must not mint one.
    pub paid_amount: u32,
    /// How many of `speed_upgrades` a player paid for.
    pub paid_speed: u32,
    /// `Config.filterSlots` slots, each naming one item.
    pub entries: Vec<Option<FilterEntry>>,
}

/// The most label lines one `/transfer_labels list` prints: a level can hold any number of
/// labels, and one reply per label would flood the chat of a large world.
pub const LIST_PAGE_SIZE: usize = 16;

/// The `[start, end)` window of a level's labels that page `page` (0-based) prints, clamped to
/// `total`. A page past the end is empty, never out of range.
pub fn list_page(total: usize, page: usize) -> (usize, usize) {
    let start = page.saturating_mul(LIST_PAGE_SIZE).min(total);
    let end = start.saturating_add(LIST_PAGE_SIZE).min(total);
    (start, end)
}

/// `Player.canInteractWithBlock(pos, 0.0)`: whether the eye is within `reach` of the block's
/// centre. A command that edits a label for a player asks this first, so a label across the
/// level is not theirs to change.
pub fn within_reach(eye: [f64; 3], block: [i32; 3], reach: f64) -> bool {
    let centre = [
        f64::from(block[0]) + 0.5,
        f64::from(block[1]) + 0.5,
        f64::from(block[2]) + 0.5,
    ];
    let distance =
        (eye[0] - centre[0]).powi(2) + (eye[1] - centre[1]).powi(2) + (eye[2] - centre[2]).powi(2);
    distance <= reach * reach
}

impl Default for LabelConfig {
    /// `new ItemFilter(...)`: a blacklist with `normal` matching and no entries,
    /// so a label just placed moves everything.
    fn default() -> Self {
        Self {
            flow: LabelFlow::Extract,
            mode: FilterMode::Blacklist,
            kind: FilterKind::Normal,
            amount_upgrades: 0,
            speed_upgrades: 0,
            paid_amount: 0,
            paid_speed: 0,
            entries: vec![None; FILTER_SLOTS],
        }
    }
}

impl LabelConfig {
    /// A label of `flow` just attached: upstream's `new ItemFilter(...)` for that
    /// label item — a blacklist with `normal` matching and no entries.
    pub fn of(flow: LabelFlow) -> Self {
        Self {
            flow,
            ..Self::default()
        }
    }

    /// The label item this label was attached with, and the one a removal hands back.
    pub fn refund_item(&self) -> &'static str {
        self.flow.item_id()
    }

    /// Sets the amount upgrades a label runs with (the command's control). The paid count
    /// follows down when the count drops below it, so a label never refunds more than it
    /// still holds; setting more than was paid leaves the paid count alone, because the
    /// extra copies were never items.
    pub fn set_amount(&mut self, amount: u32) {
        self.amount_upgrades = amount.min(AMOUNT_UPGRADES);
        self.paid_amount = self.paid_amount.min(self.amount_upgrades);
    }

    /// Sets the speed upgrades a label runs with, under the same rule as [`set_amount`].
    ///
    /// [`set_amount`]: Self::set_amount
    pub fn set_speed(&mut self, speed: u32) {
        self.speed_upgrades = speed.min(SPEED_UPGRADES);
        self.paid_speed = self.paid_speed.min(self.speed_upgrades);
    }

    /// An amount upgrade the player put in: the count and the paid count both grow.
    pub fn pay_amount(&mut self, count: u32) {
        self.amount_upgrades = self
            .amount_upgrades
            .saturating_add(count)
            .min(AMOUNT_UPGRADES);
        self.paid_amount = self
            .paid_amount
            .saturating_add(count)
            .min(self.amount_upgrades);
    }

    /// A speed upgrade the player put in.
    pub fn pay_speed(&mut self, count: u32) {
        self.speed_upgrades = self
            .speed_upgrades
            .saturating_add(count)
            .min(SPEED_UPGRADES);
        self.paid_speed = self
            .paid_speed
            .saturating_add(count)
            .min(self.speed_upgrades);
    }

    /// An amount upgrade the player took back out of the menu's slot: the
    /// running count and the paid count both drop, so the items that leave the
    /// slot are exactly the ones that stop counting.
    pub fn unpay_amount(&mut self, count: u32) {
        self.amount_upgrades = self.amount_upgrades.saturating_sub(count);
        self.paid_amount = self.paid_amount.saturating_sub(count);
    }

    /// A speed upgrade the player took back out, under the same rule as
    /// [`unpay_amount`].
    ///
    /// [`unpay_amount`]: Self::unpay_amount
    pub fn unpay_speed(&mut self, count: u32) {
        self.speed_upgrades = self.speed_upgrades.saturating_sub(count);
        self.paid_speed = self.paid_speed.saturating_sub(count);
    }

    /// Adds `by` to the count of the entry in filter slot `slot` (a wheel notch
    /// over that slot), keeping the entry's item, components and tag extra, and
    /// never dropping it below one. Answers the entry's new count; `None` when
    /// the slot names no entry.
    pub fn step_entry(&mut self, slot: usize, by: i32) -> Option<u32> {
        let entry = self.entries.get_mut(slot)?.as_mut()?;
        let stepped = if by >= 0 {
            entry.count.saturating_add(by.unsigned_abs())
        } else {
            entry.count.saturating_sub(by.unsigned_abs())
        };
        entry.count = stepped.max(1);
        Some(entry.count)
    }

    /// The label items taking this label off hands back: the label itself plus only the
    /// upgrades it still runs with and that a player paid for.
    pub fn refund_items(&self) -> u32 {
        1 + self.amount_upgrades.min(self.paid_amount) + self.speed_upgrades.min(self.paid_speed)
    }
}

impl LabelConfig {
    /// `LabelInstance.work`'s divisor: `20 - min(speed, 38) / 2` ticks between
    /// activations, never below one.
    pub fn interval_ticks(&self) -> u32 {
        let speed = self.speed_upgrades.min(SPEED_UPGRADES) / 2;
        BASE_INTERVAL_TICKS.saturating_sub(speed)
    }
    /// `Config.baseItemTransferAmount + getAmount()`: one item plus one per
    /// amount upgrade, capped at 64.
    pub fn transfer_amount(&self) -> u32 {
        BASE_ITEM_TRANSFER_AMOUNT + self.amount_upgrades.min(AMOUNT_UPGRADES)
    }
    /// What one activation may move of this label's resource: the item amount, or
    /// for a fluid label the same amount in millibuckets
    /// (`FluidFilter.work`: `amount * Config.fluidTransferMultiplier`).
    pub fn default_budget(&self) -> u32 {
        if self.flow.is_fluid() {
            self.transfer_amount()
                .saturating_mul(FLUID_TRANSFER_MULTIPLIER)
        } else {
            self.transfer_amount()
        }
    }
    /// `ItemFilter.passesFilter` and `FluidFilter.passesFilter` without a tag service:
    /// does this item or fluid pass the filter at all? A `tag` entry matches nothing
    /// here (the caller that knows the game's tags uses [`passes_filter_where`]).
    ///
    /// [`passes_filter_where`]: Self::passes_filter_where
    pub fn passes_filter(&self, item: &str) -> bool {
        self.passes_filter_where(item, &|_, _| false)
    }
    /// [`passes_filter`] with the game's tag membership: `in_tag(item, tag)` answers
    /// whether `item` is a member of `tag`, and is only asked of `tag` entries.
    ///
    /// [`passes_filter`]: Self::passes_filter
    pub fn passes_filter_where(&self, item: &str, in_tag: &dyn Fn(&str, &str) -> bool) -> bool {
        self.passes_filter_stack(item, None, in_tag)
    }
    /// [`passes_filter_where`] for a stack that may carry components: `components` is
    /// the caller's opaque token for the stack's component patch (equal exactly when
    /// the game calls two stacks `is_stackable_with`), and an entry that carries a
    /// token names that exact stack.
    ///
    /// [`passes_filter_where`]: Self::passes_filter_where
    pub fn passes_filter_stack(
        &self,
        item: &str,
        components: Option<&str>,
        in_tag: &dyn Fn(&str, &str) -> bool,
    ) -> bool {
        let matches = self.entries.iter().flatten().any(|entry| match self.kind {
            FilterKind::Mod => namespace(&entry.item) == namespace(item),
            FilterKind::Tag => match entry.tag.as_deref() {
                Some(tag) => in_tag(item, tag),
                None => in_tag(item, &entry.item),
            },
            FilterKind::ExactCount | FilterKind::Normal | FilterKind::Regulating => {
                entry.names(item, components)
            }
        });
        // `type.getFilter().test(matches)`: a whitelist wants a match, a
        // blacklist wants none.
        match self.mode {
            FilterMode::Whitelist => matches,
            FilterMode::Blacklist => !matches,
        }
    }
    /// The first entry that names `item` (`normal`, `regulating` and
    /// `exact_count` compare the item, `mod` compares the namespace; a `tag`
    /// entry names a tag, not an item, so it names nothing here). An entry
    /// that carries components is only found by the stack that has them.
    pub fn entry_for(&self, item: &str) -> Option<&FilterEntry> {
        self.entry_for_stack(item, None)
    }
    /// [`entry_for`] for a stack that may carry components.
    ///
    /// [`entry_for`]: Self::entry_for
    pub fn entry_for_stack(&self, item: &str, components: Option<&str>) -> Option<&FilterEntry> {
        self.entries.iter().flatten().find(|entry| match self.kind {
            FilterKind::Mod => namespace(&entry.item) == namespace(item),
            FilterKind::Tag => false,
            FilterKind::ExactCount | FilterKind::Normal | FilterKind::Regulating => {
                entry.names(item, components)
            }
        })
    }
    /// `ItemFilter.calculateMaxTransferAmount` / `FluidFilter.calculateMaxTransferAmount`:
    /// how much may move this time.
    ///
    /// A `regulating` entry caps it at what the destination still lacks. For items the
    /// jar caps that at four whatever the upgrades say; the fluid filter has no such cap
    /// and takes `min(needed, the default maximum)`. Every other case is the amount rule.
    pub fn budget(&self, item: &str, target: &[Slot]) -> u32 {
        self.budget_stack(item, None, target)
    }
    /// [`budget`] for a stack that may carry components: an entry that carries
    /// them is only found by that exact stack, and the destination's held count
    /// is the stacks the entry names (an entry without components keeps the
    /// item-id rule, as upstream counts item stacks).
    ///
    /// [`budget`]: Self::budget
    pub fn budget_stack(&self, item: &str, components: Option<&str>, target: &[Slot]) -> u32 {
        if self.kind != FilterKind::Regulating {
            return self.default_budget();
        }
        let Some(entry) = self.entry_for_stack(item, components) else {
            return self.default_budget();
        };
        let held = target
            .iter()
            .filter(|other| entry.names(&other.item, other.components.as_deref()))
            .fold(0u32, |sum, other| sum.saturating_add(other.count));
        let needed = entry.count.saturating_sub(held);
        if self.flow.is_fluid() {
            needed.min(self.default_budget())
        } else {
            needed.min(REGULATING_CAP)
        }
    }
    /// `ItemFilter.transferItems`: the first source slot that may be taken from
    /// and passes the filter, and how much of it moves now.
    pub fn plan(&self, source: &[Slot], target: &[Slot]) -> Option<Plan> {
        self.plan_where(source, target, &|_, _| false)
    }
    /// [`plan`] with the game's tag membership, for a label whose filter kind reads
    /// tags: the same first candidate, with `in_tag` asked of `tag` entries.
    ///
    /// [`plan`]: Self::plan
    pub fn plan_where(
        &self,
        source: &[Slot],
        target: &[Slot],
        in_tag: &dyn Fn(&str, &str) -> bool,
    ) -> Option<Plan> {
        self.plans_where(source, target, in_tag).into_iter().next()
    }
    /// Every operation this label could run this activation, in source-slot order.
    ///
    /// `ItemFilter.transferItems` walks the source's slots and, for an
    /// `exact_count` label, goes on to the next slot when the destination
    /// refuses the exact insert - so a later slot may still move. The caller
    /// tries these in turn and keeps the first that completes. Every other kind
    /// has one candidate (the first passing slot) and keeps what it moved,
    /// because upstream breaks after its first transfer.
    pub fn plans_where(
        &self,
        source: &[Slot],
        target: &[Slot],
        in_tag: &dyn Fn(&str, &str) -> bool,
    ) -> Vec<Plan> {
        let mut plans = Vec::new();
        for slot in source.iter().filter(|slot| slot.count > 0 && slot.can_take) {
            if !self.passes_filter_stack(&slot.item, slot.components.as_deref(), in_tag) {
                continue;
            }
            // The move filter is as exact as the entry that planned it: a
            // component-carrying entry carries its token into the plan.
            let components = self
                .entry_for_stack(&slot.item, slot.components.as_deref())
                .and_then(|entry| entry.components.clone());
            if self.kind != FilterKind::ExactCount {
                let amount = self
                    .budget_stack(&slot.item, slot.components.as_deref(), target)
                    .min(slot.count);
                if amount > 0 {
                    plans.push(Plan {
                        item: slot.item.clone(),
                        amount,
                        components,
                    });
                }
                break;
            }
            // Upstream's exact arm skips a slot whose exact amount it cannot
            // satisfy and goes on to the next one - and a slot whose insert the
            // destination refuses is skipped the same way, which is why every
            // satisfiable slot is a candidate here.
            if let Some(amount) = self.exact_amount(slot, source).filter(|amount| *amount > 0) {
                plans.push(Plan {
                    item: slot.item.clone(),
                    amount,
                    components,
                });
            }
        }
        plans
    }
    /// `ExactCountFilterExtra`: how many of the slot's item one operation moves - the
    /// entry's number - when the source can supply it across its slots; `None` when it
    /// cannot, or when the number is above the amount-rule budget (upstream refuses an
    /// exact amount above the default maximum). An item no entry names keeps the
    /// amount rule, exactly as upstream leaves `maxAmount` at its default.
    fn exact_amount(&self, slot: &Slot, source: &[Slot]) -> Option<u32> {
        let Some(entry) = self.entry_for_stack(&slot.item, slot.components.as_deref()) else {
            return Some(self.default_budget().min(slot.count));
        };
        if entry.count == 0 || entry.count > self.default_budget() {
            return None;
        }
        let available = source
            .iter()
            .filter(|other| other.can_take && entry.names(&other.item, other.components.as_deref()))
            .fold(0u32, |sum, other| sum.saturating_add(other.count));
        (available >= entry.count).then_some(entry.count)
    }
    /// Whether a move that took `moved` of a planned `planned` is the whole
    /// operation: `exact_count` is all-or-nothing (upstream simulates the insert
    /// first and skips what does not fit), every other kind keeps what it got.
    pub fn move_is_complete(&self, planned: u32, moved: u32) -> bool {
        self.kind != FilterKind::ExactCount || moved == planned
    }
    /// `LabelInstance.work`: `gameTime % (20 - speed) == 0`.
    pub fn is_due(&self, game_time: i64) -> bool {
        let interval = i64::from(self.interval_ticks().max(1));
        game_time.rem_euclid(interval) == 0
    }
    /// The label's saved text: one `key=value` line each, the entries by slot.
    pub fn encode(&self) -> String {
        let mut text = format!(
            "mode={}\nkind={}\nflow={}\namount={}\nspeed={}\npaid_amount={}\npaid_speed={}",
            self.mode.name(),
            self.kind.name(),
            self.flow.name(),
            self.amount_upgrades,
            self.speed_upgrades,
            self.paid_amount,
            self.paid_speed
        );
        for (slot, entry) in self.entries.iter().enumerate() {
            if let Some(entry) = entry {
                text.push_str(&format!("\nslot{slot}={},{}", entry.item, entry.count));
                if let Some(components) = &entry.components {
                    // The token is the caller's hex text: no `;` in it, and an
                    // old text (no `;`) still reads.
                    text.push(';');
                    text.push_str(components);
                }
                if let Some(tag) = &entry.tag {
                    // Its own line: a text written before the tag extra has none
                    // and still reads, and a tag never collides with a token.
                    text.push_str(&format!("\ntag{slot}={tag}"));
                }
            }
        }
        text
    }
    /// The label `text` was written by [`LabelConfig::encode`]; `None` for a
    /// text this version cannot read whole.
    pub fn decode(text: &str) -> Option<LabelConfig> {
        let mut label = LabelConfig::default();
        let mut paid_seen = false;
        if text.is_empty() {
            return None;
        }
        for line in text.lines() {
            let (key, value) = line.split_once('=')?;
            match key {
                "mode" => label.mode = FilterMode::parse(value)?,
                "kind" => label.kind = FilterKind::parse(value)?,
                // A text written before the insert label existed has no `flow`: the
                // item that was attached then was the extract label, which stays the
                // default, so an old save keeps working unchanged.
                "flow" => label.flow = LabelFlow::parse(value)?,
                "amount" => label.amount_upgrades = value.parse().ok()?,
                "speed" => label.speed_upgrades = value.parse().ok()?,
                "paid_amount" => {
                    label.paid_amount = value.parse().ok()?;
                    paid_seen = true;
                }
                "paid_speed" => {
                    label.paid_speed = value.parse().ok()?;
                    paid_seen = true;
                }
                _ if key.starts_with("tag") => {
                    let slot: usize = key.strip_prefix("tag")?.parse().ok()?;
                    if slot >= FILTER_SLOTS || value.is_empty() {
                        return None;
                    }
                    label.entries.get_mut(slot)?.as_mut()?.tag = Some(value.to_owned());
                }
                _ => {
                    let slot: usize = key.strip_prefix("slot")?.parse().ok()?;
                    let (head, components) = match value.split_once(';') {
                        Some((head, token)) => (head, Some(token.to_owned())),
                        None => (value, None),
                    };
                    let (item, count) = head.rsplit_once(',')?;
                    let count: u32 = count.parse().ok()?;
                    if item.is_empty() || slot >= FILTER_SLOTS {
                        return None;
                    }
                    label.entries[slot] = Some(FilterEntry {
                        item: item.to_owned(),
                        count,
                        components,
                        tag: None,
                    });
                }
            }
        }
        if !paid_seen {
            // A 0.2.0 text named no paid counts: its upgrades were items the player put in
            // before the command could set them, so they stay refundable.
            label.paid_amount = label.amount_upgrades;
            label.paid_speed = label.speed_upgrades;
        }
        Some(label)
    }
}

/// The namespace of an item id (`transfer_labels:label` → `transfer_labels`).
fn namespace(item: &str) -> &str {
    item.split_once(':').map_or(item, |(id, _)| id)
}

/// Whether two component tokens name the same patch. The empty token is the
/// empty patch, so no token and the empty token agree (an upgrade slot builds its
/// stack without one, while a real plain stack carries the empty token).
fn same_components(a: Option<&str>, b: Option<&str>) -> bool {
    a.unwrap_or_default() == b.unwrap_or_default()
}

/// One container slot as the pin's container helper reports it: what it holds,
/// how many, whether it may be emptied, and the held stack's component token.
/// The target side of a plan reuses it - only `item`, `components` and `count`
/// are read there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub item: String,
    pub count: u32,
    pub can_take: bool,
    /// The slot stack's component token; `None` when the caller has none (an old
    /// saved text, a command-made entry).
    pub components: Option<String>,
}

/// What one activation should move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub item: String,
    pub amount: u32,
    /// The components of the stack the plan was made from, so the move takes
    /// from exactly that stack when the label's entry names it.
    pub components: Option<String>,
}

/// A label's place: the block it is stuck to and the face it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabelKey {
    pub pos: [i32; 3],
    pub face: Face,
}

impl LabelKey {
    /// The key's saved form, `x,y,z,face`.
    pub fn text(&self) -> String {
        format!(
            "{},{},{},{}",
            self.pos[0],
            self.pos[1],
            self.pos[2],
            self.face.name()
        )
    }
    /// The key `text` names, as [`LabelKey::text`] wrote it.
    pub fn parse(text: &str) -> Option<LabelKey> {
        let mut words = text.split(',');
        let x = words.next()?.parse().ok()?;
        let y = words.next()?.parse().ok()?;
        let z = words.next()?.parse().ok()?;
        let face = Face::parse(words.next()?)?;
        words.next().is_none().then_some(LabelKey {
            pos: [x, y, z],
            face,
        })
    }
    /// The block across the labelled face: the one a label transfers to or from.
    pub fn target(&self) -> [i32; 3] {
        let [x, y, z] = self.pos;
        let [dx, dy, dz] = self.face.offset();
        [x + dx, y + dy, z + dz]
    }
    /// The side the labelled block is reached through.
    pub fn from_face(&self) -> Face {
        self.face
    }
    /// The side the neighbouring block is reached through.
    pub fn to_face(&self) -> Face {
        self.face.opposite()
    }
    /// `ItemFilter.work` / `FluidFilter.work`: the two blocks a label joins, as
    /// (source, destination).
    ///
    /// An extract label takes from the block it is stuck to and gives to the block
    /// across the face; an insert label is the same pair with the roles swapped, so
    /// its destination is the labelled block itself. The fluid labels join the same
    /// pair, only through the fluid capability instead of the item one.
    pub fn endpoints(self, flow: LabelFlow) -> (Endpoint, Endpoint) {
        let labelled = Endpoint {
            pos: self.pos,
            face: self.from_face(),
        };
        let neighbour = Endpoint {
            pos: self.target(),
            face: self.to_face(),
        };
        if flow.is_extract() {
            (labelled, neighbour)
        } else {
            (neighbour, labelled)
        }
    }
}

/// Every label in one level (`LabelStorage`, as a level attachment).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelStore {
    labels: BTreeMap<LabelKey, LabelConfig>,
}

impl LabelStore {
    pub fn len(&self) -> usize {
        self.labels.len()
    }
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }
    pub fn insert(&mut self, key: LabelKey, label: LabelConfig) {
        self.labels.insert(key, label);
    }
    pub fn get(&self, key: &LabelKey) -> Option<&LabelConfig> {
        self.labels.get(key)
    }
    pub fn get_mut(&mut self, key: &LabelKey) -> Option<&mut LabelConfig> {
        self.labels.get_mut(key)
    }
    pub fn remove(&mut self, key: &LabelKey) -> Option<LabelConfig> {
        self.labels.remove(key)
    }
    /// Every label attached to the block at `pos` for which `keep` says false comes
    /// off: its block was broken or replaced by one that no longer answers it
    /// (`block_changed` cleanup). Returns how many were removed.
    pub fn remove_at_where(
        &mut self,
        pos: [i32; 3],
        mut keep: impl FnMut(&LabelKey, &LabelConfig) -> bool,
    ) -> usize {
        let before = self.labels.len();
        self.labels
            .retain(|key, label| key.pos != pos || keep(key, label));
        before - self.labels.len()
    }
    pub fn keys(&self) -> impl Iterator<Item = &LabelKey> {
        self.labels.keys()
    }
    /// The store as the attachment's compound holds it: one record per label,
    /// in key order.
    pub fn encode(&self) -> Vec<(String, String)> {
        self.labels
            .iter()
            .map(|(key, label)| (key.text(), label.encode()))
            .collect()
    }
    /// The store `records` describe. A record this version cannot read is
    /// dropped, as upstream's loader would keep going.
    pub fn decode(records: &[(String, String)]) -> LabelStore {
        let mut store = LabelStore::default();
        for (key, text) in records {
            let Some(key) = LabelKey::parse(key) else {
                continue;
            };
            let Some(label) = LabelConfig::decode(text) else {
                continue;
            };
            store.insert(key, label);
        }
        store
    }
}

// ---------------------------------------------------------------------------
// The label's client billboard (gap 5)
// ---------------------------------------------------------------------------

/// The side of a label's billboard in blocks: the whole face, as upstream draws
/// it (`LabelClientEvents.onRender`, `size = 1.0f`).
pub const BILLBOARD_SIZE: f32 = 1.0;

/// How far off the face the billboard sits, in blocks: upstream draws each
/// quad at `±0.001` from the face plane.
pub const BILLBOARD_OFFSET: f64 = 0.001;

/// One label's billboard: the square its icon is drawn on, in world space.
///
/// The icon is a flat quad on the face the label covers. The local x axis runs
/// along the face's right, y along its up and z out of the face, so the quad
/// lies in the face's plane and its front looks away from the block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Billboard {
    /// Where the square's local (0, 0) corner lands, in world blocks.
    pub origin: [f64; 3],
    /// Row-major 3x4: local x and y scaled by [`BILLBOARD_SIZE`], z the face's
    /// outward normal.
    pub transform: [f32; 12],
}

impl Billboard {
    /// The corner local (`x`, `y`) lands on, in world blocks.
    pub fn corner(&self, x: f32, y: f32) -> [f64; 3] {
        let t = self.transform;
        [
            self.origin[0] + f64::from(x * t[0] + y * t[1]),
            self.origin[1] + f64::from(x * t[4] + y * t[5]),
            self.origin[2] + f64::from(x * t[8] + y * t[9]),
        ]
    }

    /// The square's centre, in world blocks.
    pub fn centre(&self) -> [f64; 3] {
        self.corner(0.5, 0.5)
    }
}

impl LabelKey {
    /// The billboard this label draws on its face: the face's whole square,
    /// [`BILLBOARD_OFFSET`] off it, facing out.
    pub fn billboard(&self) -> Billboard {
        let normal = self.face.offset().map(f64::from);
        // The face's up: the world's up on the side faces; north on the top and
        // south under the bottom, so the icon reads upright seen from outside.
        let up = match self.face {
            Face::Up => [0.0, 0.0, -1.0],
            Face::Down => [0.0, 0.0, 1.0],
            _ => [0.0, 1.0, 0.0],
        };
        // The face's right: up x normal, so (right, up, normal) is right-handed
        // and the quad's front looks out of the face.
        let right = [
            up[1] * normal[2] - up[2] * normal[1],
            up[2] * normal[0] - up[0] * normal[2],
            up[0] * normal[1] - up[1] * normal[0],
        ];
        let centre = [
            f64::from(self.pos[0]) + 0.5 + normal[0] * (0.5 + BILLBOARD_OFFSET),
            f64::from(self.pos[1]) + 0.5 + normal[1] * (0.5 + BILLBOARD_OFFSET),
            f64::from(self.pos[2]) + 0.5 + normal[2] * (0.5 + BILLBOARD_OFFSET),
        ];
        let half = f64::from(BILLBOARD_SIZE) / 2.0;
        let origin = [
            centre[0] - (right[0] + up[0]) * half,
            centre[1] - (right[1] + up[1]) * half,
            centre[2] - (right[2] + up[2]) * half,
        ];
        let side = BILLBOARD_SIZE;
        Billboard {
            origin,
            transform: [
                right[0] as f32 * side,
                up[0] as f32 * side,
                normal[0] as f32,
                0.0,
                right[1] as f32 * side,
                up[1] as f32 * side,
                normal[1] as f32,
                0.0,
                right[2] as f32 * side,
                up[2] as f32 * side,
                normal[2] as f32,
                0.0,
            ],
        }
    }
}

/// Every label's billboard and the flow whose icon it draws, in key order.
pub fn billboards(store: &LabelStore) -> Vec<(LabelFlow, Billboard)> {
    store
        .keys()
        .filter_map(|key| store.get(key).map(|label| (label.flow, key.billboard())))
        .collect()
}

// ---------------------------------------------------------------------------
// Where a billboard lands on the picture (the client half's screen geometry)
// ---------------------------------------------------------------------------

/// The client camera a billboard is seen through: the eye, the view angles and
/// the picture it is drawn into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The eye, in world blocks.
    pub eye: [f64; 3],
    /// View yaw in degrees: 0 looks south (+Z), 90 west (-X).
    pub yaw: f64,
    /// View pitch in degrees: positive looks down.
    pub pitch: f64,
    /// Vertical field of view in degrees (the game's FOV setting).
    pub fov: f64,
    /// The picture's size in pixels.
    pub size: [u32; 2],
}

impl Billboard {
    /// The square's rectangle on the picture as `[x0, y0, x1, y1]`, pixels,
    /// clamped to it; `None` when a corner is behind the camera or the square
    /// falls outside the picture.
    pub fn screen_rect(&self, camera: &Camera) -> Option<[f64; 4]> {
        let first = camera.project(self.corner(0.0, 0.0))?;
        let mut rect = [first[0], first[1], first[0], first[1]];
        for (x, y) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let [px, py] = camera.project(self.corner(x, y))?;
            rect[0] = rect[0].min(px);
            rect[1] = rect[1].min(py);
            rect[2] = rect[2].max(px);
            rect[3] = rect[3].max(py);
        }
        let (width, height) = (f64::from(camera.size[0]), f64::from(camera.size[1]));
        rect[0] = rect[0].clamp(0.0, width);
        rect[2] = rect[2].clamp(0.0, width);
        rect[1] = rect[1].clamp(0.0, height);
        rect[3] = rect[3].clamp(0.0, height);
        (rect[2] > rect[0] && rect[3] > rect[1]).then_some(rect)
    }
}

/// The nearest a point may be to the camera to be drawn.
const NEAR_PLANE: f64 = 0.05;

impl Camera {
    /// The camera's unit axes: forward, right and up. Yaw turns about the
    /// world's up, pitch tips forward down.
    fn axes(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        let forward = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let right = [-yaw.cos(), 0.0, -yaw.sin()];
        let up = cross(right, forward);
        (forward, right, up)
    }

    /// Where a world point lands on the picture, pixels, or `None` behind the
    /// near plane.
    fn project(&self, point: [f64; 3]) -> Option<[f64; 2]> {
        let (forward, right, up) = self.axes();
        let delta = [
            point[0] - self.eye[0],
            point[1] - self.eye[1],
            point[2] - self.eye[2],
        ];
        let depth = dot(delta, forward);
        if depth <= NEAR_PLANE {
            return None;
        }
        let tan_y = (self.fov.to_radians() / 2.0).tan();
        let width = f64::from(self.size[0]);
        let height = f64::from(self.size[1]);
        let ndc_x = dot(delta, right) / depth / (tan_y * width / height);
        let ndc_y = dot(delta, up) / depth / tan_y;
        let px = (ndc_x + 1.0) / 2.0 * width;
        let py = (1.0 - ndc_y) / 2.0 * height;
        Some([px, py])
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

// ---------------------------------------------------------------------------
// The label menu (upstream's Titanium addon container)
// ---------------------------------------------------------------------------

/// The item that opens a label's menu (upstream's `label_accessor`).
pub const ACCESSOR_ITEM: &str = "transfer_labels:label_accessor";

/// Whether `item` attaches a label: one of the four label items. The accessor
/// opens a menu, so it is not one.
pub fn is_label_item(item: &str) -> bool {
    LabelFlow::of_item(item).is_some()
}

/// The label menu is a chest menu of this many rows (`native_open_menu`).
pub const MENU_ROWS: u8 = 6;
/// The menu's own slots (the chest part); the player's 36 slots follow them.
pub const MENU_SLOTS: usize = MENU_ROWS as usize * 9;
/// The slot that toggles whitelist/blacklist.
pub const MENU_WHITELIST_SLOT: usize = 20;
/// The slot that cycles the filter kind.
pub const MENU_KIND_SLOT: usize = 21;
/// The slot that holds the amount upgrade items.
pub const MENU_AMOUNT_SLOT: usize = 22;
/// The slot that holds the speed upgrade items.
pub const MENU_SPEED_SLOT: usize = 23;
/// The player's inventory slots that follow the menu's own.
pub const MENU_INVENTORY_SLOTS: usize = 36;

/// A filter slot's storage, as a menu slot backed by the label's own saved
/// entries reads and writes it: what one slot of the filter grid keeps.
///
/// The click path edits the whole menu (`click_menu_state`); a slot the game
/// backs with the label's storage is written one slot at a time by the menu
/// engine, so the rule is stated here once and both paths use it.
///
/// `entry` is what the slot holds now, `item` and `components` the offered
/// stack, `max` the slot's capacity: the entry it becomes and how many went in,
/// or `None` when it refuses (another item, another component patch, or no room).
pub fn filter_slot_insert(
    entry: Option<&FilterEntry>,
    item: &str,
    components: Option<&str>,
    amount: u32,
    max: u32,
) -> Option<(FilterEntry, u32)> {
    let max = max.max(1);
    let room = match entry {
        None => max,
        Some(held) if held.names(item, components) => max.saturating_sub(held.count),
        Some(_) => return None,
    };
    let went = amount.min(room);
    if went == 0 {
        return None;
    }
    let mut next = entry.cloned().unwrap_or(FilterEntry {
        item: item.to_owned(),
        count: 0,
        components: components.map(str::to_owned),
        tag: None,
    });
    next.count = next.count.saturating_add(went);
    Some((next, went))
}

/// What a filter slot gives back of the stack it holds: the entry left behind
/// (`None` once it emptied) and how many came out, or `None` when the slot holds
/// none of that stack.
pub fn filter_slot_extract(
    entry: Option<&FilterEntry>,
    item: &str,
    components: Option<&str>,
    amount: u32,
) -> Option<(Option<FilterEntry>, u32)> {
    let held = entry?;
    if !held.names(item, components) {
        return None;
    }
    let came = amount.min(held.count);
    if came == 0 {
        return None;
    }
    let left = held.count - came;
    let mut next = held.clone();
    next.count = left;
    Some(((left > 0).then_some(next), came))
}

/// Vanilla's `ClickType.PICKUP` id: the click that picks up, places or swaps.
pub const PICKUP: i32 = 0;
/// Vanilla's `ClickType.QUICK_MOVE` id: shift-click moves a whole stack between
/// the menu and the player's inventory.
pub const QUICK_MOVE: i32 = 1;
/// Vanilla's `ClickType.SWAP` id: a number key (or the offhand key) over a slot
/// swaps it with that hotbar slot.
pub const SWAP: i32 = 2;
/// Vanilla's `ClickType.THROW` id: the drop key throws one item (button 0) or the
/// whole stack (button 1) out of the slot under the cursor, or off the cursor
/// outside the menu.
pub const THROW: i32 = 4;

/// A stack as a menu click sees it: the item id, its count and its components.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub item: String,
    pub count: u32,
    /// The caller's opaque component token for this stack (see
    /// [`FilterEntry::components`]); `None` when the caller has none.
    pub components: Option<String>,
}

/// Where one click in the label menu landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    /// A filter grid slot (`FILTER_SLOTS` of them, slots 0..20).
    Filter(usize),
    /// The whitelist/blacklist button.
    Whitelist,
    /// The filter-kind button.
    Kind,
    /// The amount upgrade slot.
    Amount,
    /// The speed upgrade slot.
    Speed,
    /// One of the player's own inventory slots below the menu: `index` is the slot in the
    /// menu's order, `0..27` the main inventory and `27..36` the hotbar (the menu lists the
    /// main inventory first, as `native_menu_inventory_slot` numbers them).
    Inventory(usize),
    /// Outside the menu (`-999`).
    Outside,
    /// A menu slot the label does not use.
    Other,
}

/// What one click left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clicked {
    /// The cursor's stack after the click.
    pub cursor: Option<Stack>,
    /// The clicked slot's stack after the click, when the click wrote it.
    pub slot: Option<Option<Stack>>,
    /// The other menu slots the click wrote (index in the menu's slot list): the far
    /// side of a shift move or a number-key swap.
    pub moved: Vec<(usize, Option<Stack>)>,
    /// The stacks a drop key took out of the menu: the caller throws them into the world.
    pub dropped: Vec<Stack>,
}

/// The menu slot a click `slot` landed on (the menu's own slots first, then the
/// player's inventory, as `native_menu_clicked` numbers them).
pub fn menu_target(slot: i32) -> MenuTarget {
    if slot == -999 {
        return MenuTarget::Outside;
    }
    let Ok(slot) = usize::try_from(slot) else {
        return MenuTarget::Other;
    };
    match slot {
        0..=19 => MenuTarget::Filter(slot),
        20 => MenuTarget::Whitelist,
        21 => MenuTarget::Kind,
        22 => MenuTarget::Amount,
        23 => MenuTarget::Speed,
        slot if (MENU_SLOTS..MENU_SLOTS + MENU_INVENTORY_SLOTS).contains(&slot) => {
            MenuTarget::Inventory(slot - MENU_SLOTS)
        }
        _ => MenuTarget::Other,
    }
}

impl MenuTarget {
    /// The menu slot this target names, as the menu's slot list numbers it: the clicked
    /// index a click's own write goes to.
    pub fn menu_index(self) -> Option<usize> {
        match self {
            Self::Filter(index) => Some(index),
            Self::Whitelist => Some(MENU_WHITELIST_SLOT),
            Self::Kind => Some(MENU_KIND_SLOT),
            Self::Amount => Some(MENU_AMOUNT_SLOT),
            Self::Speed => Some(MENU_SPEED_SLOT),
            Self::Inventory(index) => Some(MENU_SLOTS + index),
            Self::Outside | Self::Other => None,
        }
    }
}

// ---------------------------------------------------------------------------
// The client half of the label's screen
// ---------------------------------------------------------------------------

/// A label menu's title: the one string both halves agree on, so a client can
/// tell the label's menu from another chest menu. `open_label_menu` opens it and
/// [`label_from_title`] reads it back.
pub fn menu_title(key: LabelKey) -> String {
    format!(
        "Transfer Label: {}, {}, {} {}",
        key.pos[0],
        key.pos[1],
        key.pos[2],
        key.face.name()
    )
}

/// The label a menu title names, if the title is a label menu's (see
/// [`menu_title`]): the place it was opened for.
pub fn label_from_title(title: &str) -> Option<LabelKey> {
    let rest = title.strip_prefix("Transfer Label: ")?;
    let mut words = rest.split([',', ' ']).filter(|word| !word.is_empty());
    let x = words.next()?.parse().ok()?;
    let y = words.next()?.parse().ok()?;
    let z = words.next()?.parse().ok()?;
    let face = Face::parse(words.next()?)?;
    words.next().is_none().then_some(LabelKey {
        pos: [x, y, z],
        face,
    })
}

/// One wheel notch's step over an entry: an item steps by one, a fluid by a
/// bucket ([`FLUID_TRANSFER_MULTIPLIER`] mB), times the step button's multiplier.
pub fn wheel_step(fluid: bool, multiplier: u32) -> u32 {
    let unit = if fluid { FLUID_TRANSFER_MULTIPLIER } else { 1 };
    unit.saturating_mul(multiplier.max(1))
}

/// The step multiplier after one click of the step button: 1 -> 10 -> 100 -> 1.
/// The state's unset default (0), which the button shows and the wheel reads as
/// x1, steps as 1 does: the first click is x10.
pub fn next_multiplier(multiplier: u32) -> u32 {
    match multiplier {
        0 | 1 => 10,
        10 => 100,
        _ => 1,
    }
}

/// What the step button shows.
pub fn step_label(multiplier: u32) -> String {
    format!("Wheel step: x{}", multiplier.max(1))
}

/// The wheel's step multiplier after the label menu's open state changed from
/// `before` to `after`: a menu that just opened (or switched to another label)
/// starts at x1, as a fresh menu should - upstream's scroll amount is per slot,
/// so nothing of one menu carries into the next - while a menu that stays open
/// keeps the multiplier its button set.
pub fn multiplier_after_screen(
    multiplier: u32,
    before: Option<LabelKey>,
    after: Option<LabelKey>,
) -> u32 {
    match after {
        Some(opened) if before != Some(opened) => 1,
        _ => multiplier,
    }
}

/// The line one wheel notch sends: the command that steps entry `slot` by `by`
/// (positive up), through the same `run_mod_command` a typed line takes.
pub fn step_command(key: LabelKey, slot: usize, by: i32) -> String {
    format!(
        "transfer_labels step {} {} {} {} {} {}",
        key.pos[0],
        key.pos[1],
        key.pos[2],
        key.face.name(),
        slot,
        by
    )
}

/// The step button's rectangle from the menu panel's: a strip under the filter
/// rows, right of the "Inventory" label, where no slot is drawn.
pub fn step_button(panel: [f32; 4]) -> [f32; 4] {
    // Wide enough for the longest label ("Wheel step: x100"), inside the panel.
    [panel[0] + 60.0, panel[1] + 127.0, 114.0, 11.0]
}

/// Whether `at` is inside `rect` (`[x, y, w, h]`): the hit test of the drawn widgets.
pub fn in_rect(rect: [f32; 4], at: [f32; 2]) -> bool {
    at[0] >= rect[0] && at[1] >= rect[1] && at[0] < rect[0] + rect[2] && at[1] < rect[1] + rect[3]
}

/// One click in the label menu (`AbstractContainerMenu.clicked`, as the mod
/// implements it): the label's own slots edit it in place, the player's
/// inventory slots only move what is on the cursor. `slot_stack` is the clicked
/// slot's stack for the inventory, which the label does not own; `inventory` is
/// the player's 36 slots and `max_of` the stack limit of one item id.
#[expect(
    clippy::too_many_arguments,
    reason = "one click's whole context at once: where it landed, its button and mode, the cursor, the slot and the inventory it can write"
)]
pub fn click_menu(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    mode: i32,
    cursor: Option<Stack>,
    slot_stack: Option<Stack>,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
) -> Clicked {
    let unchanged = Clicked {
        cursor: cursor.clone(),
        slot: None,
        moved: Vec::new(),
        dropped: Vec::new(),
    };
    match mode {
        QUICK_MOVE => return quick_move(label, target, inventory, max_of, unchanged),
        SWAP => return swap(label, target, button, cursor, inventory, unchanged),
        THROW => return throw(label, target, button, cursor, slot_stack, unchanged),
        PICKUP => {}
        // Clone (3), quick craft (5) and pickup all (6) are not carried (notes.md).
        _ => return unchanged,
    }
    // The smallest stack limit of the items this click involves: a conservative bound,
    // since the game refuses an over-limit write and the transaction then changes nothing.
    let max_stack = [&cursor, &slot_stack]
        .into_iter()
        .flatten()
        .map(|stack| max_of(&stack.item))
        .min()
        .unwrap_or(64)
        .max(1);
    match target {
        MenuTarget::Filter(index) => {
            let Some(entry) = label.entries.get_mut(index) else {
                return unchanged;
            };
            let current = entry.clone().map(|entry| Stack {
                item: entry.item,
                count: entry.count,
                components: entry.components,
            });
            let (cursor, slot) = pickup(cursor, current, max_stack, button);
            *entry = slot.clone().map(|stack| FilterEntry {
                item: stack.item,
                count: stack.count,
                components: stack.components,
                tag: None,
            });
            Clicked {
                cursor,
                slot: Some(slot),
                moved: Vec::new(),
                dropped: Vec::new(),
            }
        }
        MenuTarget::Whitelist => {
            label.mode = match label.mode {
                FilterMode::Whitelist => FilterMode::Blacklist,
                FilterMode::Blacklist => FilterMode::Whitelist,
            };
            unchanged
        }
        MenuTarget::Kind => {
            label.kind = match (label.kind, button) {
                (FilterKind::Normal, 1) => FilterKind::Regulating,
                (FilterKind::Normal, _) => FilterKind::Mod,
                (FilterKind::Mod, 1) => FilterKind::Normal,
                (FilterKind::Mod, _) => FilterKind::Regulating,
                (FilterKind::Regulating, 1) => FilterKind::Mod,
                (FilterKind::Regulating, _) => FilterKind::Normal,
                // The button cycles the three kinds it always did. A tag kind
                // stays so the click can scroll its entries' kept tags
                // (`TagFilterExtra.nextTag`/`previousTag`, done by the caller,
                // which owns the tag service); an exact-count kind is set by the
                // command, and a click on it returns to the cycle.
                (FilterKind::Tag, _) => FilterKind::Tag,
                (FilterKind::ExactCount, _) => FilterKind::Normal,
            };
            unchanged
        }
        MenuTarget::Amount => upgrade_click(label, cursor, button, max_stack, Upgrade::Amount),
        MenuTarget::Speed => upgrade_click(label, cursor, button, max_stack, Upgrade::Speed),
        MenuTarget::Inventory(_) => {
            let (cursor, slot) = pickup(cursor, slot_stack, max_stack, button);
            Clicked {
                cursor,
                slot: Some(slot),
                moved: Vec::new(),
                dropped: Vec::new(),
            }
        }
        MenuTarget::Outside | MenuTarget::Other => unchanged,
    }
}

/// Vanilla's `ClickType.CLONE` id: the middle button, which in creative copies a
/// slot's stack onto the cursor.
pub const CLONE: i32 = 3;
/// Vanilla's `ClickType.QUICK_CRAFT` id: a drag's start, its slots and its end.
pub const QUICK_CRAFT: i32 = 5;
/// Vanilla's `ClickType.PICKUP_ALL` id: a double click, which gathers matching
/// stacks into the cursor.
pub const PICKUP_ALL: i32 = 6;

/// A quick-craft drag in progress: its kind (0 split evenly, 1 one each, 2 clone)
/// and the menu slots it has crossed, in the order the drag reached them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drag {
    pub kind: u8,
    pub slots: Vec<usize>,
}

impl Drag {
    /// A drag of one kind that has not crossed a slot yet.
    pub fn new(kind: u8) -> Self {
        Self {
            kind,
            slots: Vec::new(),
        }
    }
}

/// What a click needs beyond its own context: the drag it may continue or end,
/// and whether the clicking player has infinite materials (creative), which
/// only clone asks for.
#[derive(Clone, Debug, Default)]
pub struct ClickState {
    pub drag: Option<Drag>,
    pub creative: bool,
}

impl ClickState {
    /// A click state for a player who may (`creative`) or may not have
    /// infinite materials, with no drag in progress.
    pub fn new(creative: bool) -> Self {
        Self {
            drag: None,
            creative,
        }
    }
}

/// One click in the label menu, every mode (`AbstractContainerMenu.clicked`):
/// the plain click and the quick move, swap and throw of [`click_menu`], plus
/// the clone, quick craft and pickup-all modes, which need [`ClickState`]
/// (the drag they continue, the player's infinite materials).
#[expect(
    clippy::too_many_arguments,
    reason = "one click's whole context at once, as click_menu: where it landed, its button and mode, the cursor, the slot, the inventory and the state"
)]
pub fn click_menu_state(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    mode: i32,
    cursor: Option<Stack>,
    slot_stack: Option<Stack>,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    state: &mut ClickState,
) -> Clicked {
    let unchanged = Clicked {
        cursor: cursor.clone(),
        slot: None,
        moved: Vec::new(),
        dropped: Vec::new(),
    };
    match mode {
        CLONE => clone_click(
            label,
            target,
            cursor,
            inventory,
            max_of,
            state.creative,
            unchanged,
        ),
        QUICK_CRAFT => quick_craft_click(
            label, target, button, cursor, inventory, max_of, state, unchanged,
        ),
        PICKUP_ALL => pickup_all_click(label, target, button, cursor, inventory, max_of, unchanged),
        _ => click_menu(
            label, target, button, mode, cursor, slot_stack, inventory, max_of,
        ),
    }
}

/// The stack a menu slot holds, as the menu's slot list numbers it (the
/// filter grid and the two upgrade slots first, then the player's inventory):
/// a filter entry, an upgrade slot's paid copies, or an inventory slot. The two
/// button slots hold display items only, so they answer none.
fn menu_slot_stack(
    label: &LabelConfig,
    index: usize,
    inventory: &[Option<Stack>],
) -> Option<Stack> {
    match index {
        0..=19 => label
            .entries
            .get(index)
            .cloned()
            .flatten()
            .map(|entry| Stack {
                item: entry.item,
                count: entry.count,
                components: entry.components,
            }),
        22 => upgrade_view(label, Upgrade::Amount),
        23 => upgrade_view(label, Upgrade::Speed),
        20 | 21 => None,
        index if index >= MENU_SLOTS => inventory.get(index - MENU_SLOTS).cloned().flatten(),
        _ => None,
    }
}

/// The most a menu slot takes of a dragged stack: a filter or inventory slot
/// the item's own limit, an upgrade slot what it was paid for plus what the
/// label has room for. `None` when the slot refuses the stack (a button, or an
/// upgrade of another item).
fn menu_slot_max(
    label: &LabelConfig,
    index: usize,
    carried: &Stack,
    max_of: &dyn Fn(&str) -> u32,
) -> Option<u32> {
    let item_max = max_of(&carried.item).max(1);
    match index {
        0..=19 => Some(item_max),
        20 | 21 => None,
        22 | 23 => {
            if carried.item != label.refund_item() {
                return None;
            }
            let (paid, cap, taken) = if index == 22 {
                (label.paid_amount, AMOUNT_UPGRADES, label.amount_upgrades)
            } else {
                (label.paid_speed, SPEED_UPGRADES, label.speed_upgrades)
            };
            Some(paid.saturating_add(cap.saturating_sub(taken)).min(item_max))
        }
        index if index >= MENU_SLOTS => Some(item_max),
        _ => None,
    }
}

/// Writes `count` of `carried` into menu slot `index` as a drag's destination:
/// a filter entry (its tag is refilled by the caller's `keep_item_tags`), the
/// upgrade slots' paid copies, or an inventory slot (marked in `moved`).
fn menu_slot_write(
    label: &mut LabelConfig,
    index: usize,
    carried: &Stack,
    count: u32,
    moved: &mut Vec<(usize, Option<Stack>)>,
) {
    match index {
        0..=19 => {
            if let Some(entry) = label.entries.get_mut(index) {
                *entry = (count > 0).then(|| FilterEntry {
                    item: carried.item.clone(),
                    count,
                    components: carried.components.clone(),
                    tag: None,
                });
            }
        }
        22 | 23 => {
            let which = if index == 22 {
                Upgrade::Amount
            } else {
                Upgrade::Speed
            };
            let paid = match which {
                Upgrade::Amount => label.paid_amount,
                Upgrade::Speed => label.paid_speed,
            };
            if count > paid {
                pay(label, which, count - paid);
            } else {
                unpay(label, which, paid - count);
            }
        }
        index => moved.push((
            index,
            (count > 0).then(|| Stack {
                item: carried.item.clone(),
                count,
                components: carried.components.clone(),
            }),
        )),
    }
}

/// A middle click (`ClickType.CLONE`): with infinite materials and an empty
/// cursor, the clicked slot's stack lands on the cursor at its full stack size
/// (the pin's `input::CLONE` arm fills the stack to the item's limit). The slot
/// keeps its stack - a clone is a copy.
fn clone_click(
    label: &LabelConfig,
    target: MenuTarget,
    cursor: Option<Stack>,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    creative: bool,
    unchanged: Clicked,
) -> Clicked {
    if !creative || cursor.is_some() {
        return unchanged;
    }
    let Some(index) = target.menu_index() else {
        return unchanged;
    };
    let Some(stack) = menu_slot_stack(label, index, inventory) else {
        return unchanged;
    };
    let count = max_of(&stack.item).max(1);
    Clicked {
        cursor: Some(Stack { count, ..stack }),
        ..unchanged
    }
}

/// A double click (`ClickType.PICKUP_ALL`): with a stack on the cursor, every
/// matching stack of the menu - the filter grid, the upgrade slots and the
/// player's inventory - gathers into it up to the cursor's stack limit, partial
/// stacks first, walking the slots from the first (button 0) or the last. A
/// clicked slot that still holds a stack stops the gather, as vanilla returns
/// there.
fn pickup_all_click(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    cursor: Option<Stack>,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    unchanged: Clicked,
) -> Clicked {
    let Some(mut carried) = cursor else {
        return unchanged;
    };
    let Some(index) = target.menu_index() else {
        return unchanged;
    };
    if menu_slot_stack(label, index, inventory).is_some() {
        return unchanged;
    }
    let max = max_of(&carried.item).max(1);
    let slots = MENU_SLOTS + MENU_INVENTORY_SLOTS;
    let order: Vec<usize> = if button == 0 {
        (0..slots).collect()
    } else {
        (0..slots).rev().collect()
    };
    let mut moved = Vec::new();
    // Vanilla's two passes: partial stacks first, then full ones.
    for full in [false, true] {
        for index in &order {
            if carried.count >= max {
                break;
            }
            let Some(stack) = menu_slot_stack(label, *index, inventory) else {
                continue;
            };
            if stack.item != carried.item
                || !same_components(stack.components.as_deref(), carried.components.as_deref())
                || (stack.count == max) != full
            {
                continue;
            }
            let take = stack.count.min(max - carried.count);
            if take == 0 {
                continue;
            }
            let left = stack.count - take;
            match *index {
                0..=19 => {
                    if let Some(entry) = label.entries.get_mut(*index) {
                        if left == 0 {
                            *entry = None;
                        } else if let Some(entry) = entry {
                            entry.count = left;
                        }
                    }
                }
                22 | 23 => {
                    let which = if *index == 22 {
                        Upgrade::Amount
                    } else {
                        Upgrade::Speed
                    };
                    unpay(label, which, take);
                }
                other => moved.push((
                    other,
                    (left > 0).then(|| Stack {
                        count: left,
                        ..stack.clone()
                    }),
                )),
            }
            carried.count += take;
        }
    }
    Clicked {
        cursor: Some(carried),
        moved,
        ..unchanged
    }
}

/// A drag (`ClickType.QUICK_CRAFT`): the start sets the drag's kind, each crossed
/// slot joins it, and the end spreads the cursor's stack over them. The kind is
/// 0 (split evenly), 1 (one each) or 2 (clone, only with infinite materials).
#[expect(
    clippy::too_many_arguments,
    reason = "one drag click's whole context: where it landed, its button, the cursor, the inventory, the limits and the drag state"
)]
fn quick_craft_click(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    cursor: Option<Stack>,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    state: &mut ClickState,
    unchanged: Clicked,
) -> Clicked {
    let stage = button & 3;
    let kind = ((button >> 2) & 3) as u8;
    match stage {
        // `getQuickcraftType`/`isValidQuickcraftType`: split and one-each are
        // anyone's, clone needs infinite materials, and 3 is no type.
        0 => {
            let usable = kind == 0 || kind == 1 || (kind == 2 && state.creative);
            state.drag =
                (usable && state.drag.is_none() && cursor.is_some()).then_some(Drag::new(kind));
            unchanged
        }
        1 => {
            let Some(carried) = cursor else {
                return unchanged;
            };
            let Some(index) = target.menu_index() else {
                return unchanged;
            };
            let Some(drag) = state.drag.as_mut() else {
                return unchanged;
            };
            if drag.slots.contains(&index)
                || menu_slot_max(label, index, &carried, max_of).is_none()
                || menu_slot_stack(label, index, inventory).is_some_and(|held| {
                    held.item != carried.item
                        || !same_components(
                            held.components.as_deref(),
                            carried.components.as_deref(),
                        )
                })
            {
                return unchanged;
            }
            drag.slots.push(index);
            unchanged
        }
        2 => {
            let Some(drag) = state.drag.take() else {
                return unchanged;
            };
            let Some(carried) = cursor else {
                return unchanged;
            };
            if drag.slots.is_empty() {
                return unchanged;
            }
            if drag.slots.len() == 1 {
                // One slot behaves like a plain click.
                let index = drag.slots[0];
                return click_menu(
                    label,
                    menu_target(index as i32),
                    i32::from(drag.kind),
                    PICKUP,
                    Some(carried),
                    menu_slot_stack(label, index, inventory),
                    inventory,
                    max_of,
                );
            }
            let mut remaining = i64::from(carried.count);
            let item_max = max_of(&carried.item).max(1);
            let count = drag.slots.len();
            let mut moved = Vec::new();
            for index in drag.slots {
                if kind != 2 && carried.count < count as u32 {
                    continue;
                }
                let Some(max) = menu_slot_max(label, index, &carried, max_of) else {
                    continue;
                };
                let existing =
                    menu_slot_stack(label, index, inventory).map_or(0, |stack| stack.count);
                if existing > item_max {
                    continue;
                }
                let each = match kind {
                    0 => carried.count / count as u32,
                    1 => 1,
                    2 => item_max,
                    _ => carried.count,
                };
                let new_count = each.saturating_add(existing).min(max);
                if new_count == existing {
                    continue;
                }
                menu_slot_write(label, index, &carried, new_count, &mut moved);
                remaining -= i64::from(new_count) - i64::from(existing);
            }
            Clicked {
                cursor: (remaining > 0).then_some(Stack {
                    count: remaining as u32,
                    ..carried
                }),
                moved,
                ..unchanged
            }
        }
        // `getQuickcraftHeader` 3 is no stage: the drag is dropped.
        _ => {
            state.drag = None;
            unchanged
        }
    }
}
/// Whether a filter slot names `fluid`.
fn names_fluid(entry: &Option<FilterEntry>, fluid: &str) -> bool {
    entry.as_ref().is_some_and(|one| one.item == fluid)
}

/// The entry a bucket click names: the fluid its stack holds, the amount as the
/// exact/regulating number, and one of the fluid's own tags beside it
/// (`FluidFilter.setFilter` + `FluidTagFilterExtra.initTag`).
fn named_fluid(held: Option<(String, u32)>, tag: Option<&str>) -> Option<FilterEntry> {
    let (fluid, amount) = held?;
    Some(FilterEntry {
        item: fluid,
        count: amount,
        components: None,
        tag: tag.map(str::to_owned),
    })
}

/// One click into the filter grid of a fluid label: upstream's
/// `FluidFilter.setFilter(int, ItemStack)` stores the fluid an item stack holds,
/// its amount as the number the exact and regulating extras keep, and the empty
/// `FluidStack` for a stack that holds none or for an empty cursor.
///
/// The click is a ghost one: a fluid filter's slot holds no item, so the cursor
/// is not consumed. `held` is the fluid the cursor's stack holds, read by the
/// caller through the game's item-fluid capability.
pub fn click_fluid_filter(
    entry: &mut Option<FilterEntry>,
    cursor: Option<&Stack>,
    held: Option<(String, u32)>,
    tag: Option<&str>,
) {
    *entry = match cursor {
        // An empty cursor stores the empty `FluidStack`, which clears the slot.
        None => None,
        Some(_) => named_fluid(held, tag),
    };
}

/// A number-key click into a fluid label's filter grid: the hovered slot takes
/// the fluid its hotbar stack holds, the amount becoming the exact/regulating
/// number and one of the fluid's tags beside it (`FluidFilter.setFilter`), and
/// the stack stays in the hotbar - the ghost slot holds no item. A stack that
/// holds no fluid stores the empty `FluidStack`, which clears the slot.
pub fn number_key_fluid_filter(
    entry: &mut Option<FilterEntry>,
    held: Option<(String, u32)>,
    tag: Option<&str>,
) {
    *entry = named_fluid(held, tag);
}

/// Names a fluid into a fluid label's filter grid from a click that carries a
/// bucket but does not land on a grid slot (a shift move from the player's
/// inventory): the first entry of the same fluid is set to the click's fluid,
/// amount and tag, else the first empty slot takes a new entry. Answers the slot
/// it wrote, `None` when every slot holds another fluid. The write is a ghost
/// one, as [`click_fluid_filter`]'s: the caller consumes nothing.
pub fn name_fluid_into_filter(
    entries: &mut [Option<FilterEntry>],
    fluid: &str,
    amount: u32,
    tag: Option<&str>,
) -> Option<usize> {
    let at = entries.iter().position(|one| names_fluid(one, fluid));
    let at = match at {
        Some(at) => at,
        None => entries.iter().position(Option::is_none)?,
    };
    entries[at] = named_fluid(Some((fluid.to_owned(), amount)), tag);
    Some(at)
}

/// Keeps each filter entry's item tag in step with the stack a menu click put
/// there (`TagFilterExtra.initTag`): an entry the click changed to hold a stack
/// carries that item's first tag, `tag_of` answering it, so the `tag` kind
/// matches the members of one of the entry's own tags. An entry the click
/// cleared keeps none, and an entry the click did not change is not asked.
pub fn keep_item_tags(
    before: &LabelConfig,
    after: &mut LabelConfig,
    tag_of: &dyn Fn(&str) -> Option<String>,
) {
    for (old, new) in before.entries.iter().zip(after.entries.iter_mut()) {
        if old.as_ref() == new.as_ref() {
            continue;
        }
        if let Some(entry) = new.as_mut() {
            entry.tag = tag_of(&entry.item);
        }
    }
}

/// Which way a tag scroll turns (`TagFilterExtra.nextTag`/`previousTag`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagScroll {
    Next,
    Previous,
}

/// Scrolls every entry's kept tag through the tags of the item it holds
/// (`TagFilterExtra.nextTag`/`previousTag`): the next tag after the kept one,
/// wrapping to the first after the last and starting from the first when there
/// is none; the previous one, wrapping to the last. An item with no tags keeps
/// no tag, and an unavailable tag answer leaves the entry as it is. `tags_of`
/// answers an item's tags in the game's order and is asked **once per distinct
/// item**: the pin warns each call walks every tag, and one click can touch 20
/// entries.
pub fn scroll_tags(
    label: &mut LabelConfig,
    scroll: TagScroll,
    tags_of: &dyn Fn(&str) -> Option<Vec<String>>,
) {
    // One read per distinct item: the cache is the pin doc's advice made
    // structural, since a click can touch all 20 entries.
    let mut answers: BTreeMap<String, Option<Vec<String>>> = BTreeMap::new();
    for entry in label.entries.iter_mut().flatten() {
        let cached = answers.entry(entry.item.clone());
        let tags = cached.or_insert_with(|| tags_of(&entry.item));
        let Some(tags) = tags else {
            // Tags are not loaded yet: a saved tag is kept, never erased.
            continue;
        };
        if tags.is_empty() {
            entry.tag = None;
            continue;
        }
        let kept = entry.tag.as_deref();
        let position = match kept {
            Some(name) => tags.iter().position(|tag| tag == name),
            None => None,
        };
        let index = match (scroll, position) {
            (TagScroll::Next, Some(index)) => (index + 1) % tags.len(),
            (TagScroll::Next, None) => 0,
            (TagScroll::Previous, Some(index)) => (index + tags.len() - 1) % tags.len(),
            (TagScroll::Previous, None) => tags.len() - 1,
        };
        entry.tag = Some(tags[index].clone());
    }
}

/// Which upgrade a click in one of the two upgrade slots edits.
#[derive(Clone, Copy)]
enum Upgrade {
    Amount,
    Speed,
}

/// A click in an upgrade slot: copies of the label item go in and out, capped by
/// what the label can still take, and the paid count follows the slot exactly.
fn upgrade_click(
    label: &mut LabelConfig,
    cursor: Option<Stack>,
    button: i32,
    max_stack: u32,
    which: Upgrade,
) -> Clicked {
    let item = label.refund_item();
    if cursor.as_ref().is_some_and(|stack| stack.item != item) {
        return Clicked {
            cursor,
            slot: None,
            moved: Vec::new(),
            dropped: Vec::new(),
        };
    }
    let (paid, cap) = match which {
        Upgrade::Amount => (label.paid_amount, AMOUNT_UPGRADES),
        Upgrade::Speed => (label.paid_speed, SPEED_UPGRADES),
    };
    // The slot shows what was paid for; it can take at most what the label has
    // room for, so a free upgrade set by the command never turns into an item.
    let room = cap.saturating_sub(match which {
        Upgrade::Amount => label.amount_upgrades,
        Upgrade::Speed => label.speed_upgrades,
    });
    let slot_max = paid.saturating_add(room).min(max_stack.max(1));
    let current = (paid > 0).then(|| Stack {
        item: item.to_owned(),
        count: paid,
        components: None,
    });
    // No room and nothing paid: the slot takes nothing (`pickup` never places a
    // zero stack, and it floors its own limit at one, so it is not asked).
    let (cursor, slot) = if slot_max == 0 {
        (cursor, current)
    } else {
        pickup(cursor, current, slot_max, button)
    };
    let now = slot.as_ref().map_or(0, |stack| stack.count);
    match which {
        Upgrade::Amount => {
            if now > paid {
                label.pay_amount(now - paid);
            } else {
                label.unpay_amount(paid - now);
            }
        }
        Upgrade::Speed => {
            if now > paid {
                label.pay_speed(now - paid);
            } else {
                label.unpay_speed(paid - now);
            }
        }
    }
    Clicked {
        cursor,
        slot: Some(slot),
        moved: Vec::new(),
        dropped: Vec::new(),
    }
}

/// Vanilla's `Slot` pickup rules for one slot: left click takes all / places all /
/// merges / swaps, right click takes half / places one / merges one.
fn pickup(
    cursor: Option<Stack>,
    slot: Option<Stack>,
    max_stack: u32,
    button: i32,
) -> (Option<Stack>, Option<Stack>) {
    let max_stack = max_stack.max(1);
    match (cursor, slot) {
        (None, None) => (None, None),
        (None, Some(held)) => {
            if button == 1 {
                let take = held.count.div_ceil(2);
                let left = held.count - take;
                (
                    Some(Stack {
                        item: held.item.clone(),
                        count: take,
                        components: held.components.clone(),
                    }),
                    (left > 0).then_some(Stack {
                        item: held.item,
                        count: left,
                        components: held.components,
                    }),
                )
            } else {
                (Some(held), None)
            }
        }
        (Some(carried), None) => {
            let place = if button == 1 {
                1
            } else {
                carried.count.min(max_stack)
            };
            (
                (carried.count > place).then(|| Stack {
                    item: carried.item.clone(),
                    count: carried.count - place,
                    components: carried.components.clone(),
                }),
                Some(Stack {
                    item: carried.item,
                    count: place,
                    components: carried.components,
                }),
            )
        }
        // Only stacks the game would stack merge (same item and components).
        (Some(carried), Some(held))
            if carried.item == held.item
                && same_components(carried.components.as_deref(), held.components.as_deref()) =>
        {
            let room = max_stack.saturating_sub(held.count);
            let add = if button == 1 {
                1.min(carried.count).min(room)
            } else {
                carried.count.min(room)
            };
            (
                (carried.count > add).then(|| Stack {
                    item: carried.item.clone(),
                    count: carried.count - add,
                    components: carried.components.clone(),
                }),
                Some(Stack {
                    item: held.item,
                    count: held.count + add,
                    components: held.components,
                }),
            )
        }
        (Some(carried), Some(held)) => {
            if button == 1 || carried.count > max_stack {
                (Some(carried), Some(held))
            } else {
                (Some(held), Some(carried))
            }
        }
    }
}

/// The menu index of hotbar slot `button` (`0..9`) in a chest menu: the menu's inventory
/// region lists the main inventory first (27 slots), then the hotbar.
pub fn hotbar_index(button: i32) -> Option<usize> {
    (0..9)
        .contains(&button)
        .then_some(MENU_SLOTS + 27 + button as usize)
}

/// What an upgrade slot shows: the copies of the label item that were paid for.
fn upgrade_view(label: &LabelConfig, which: Upgrade) -> Option<Stack> {
    let paid = match which {
        Upgrade::Amount => label.paid_amount,
        Upgrade::Speed => label.paid_speed,
    };
    (paid > 0).then(|| Stack {
        item: label.refund_item().to_owned(),
        count: paid,
        components: None,
    })
}

/// Pays `count` into `which` (the item came from a click that placed it there).
fn pay(label: &mut LabelConfig, which: Upgrade, count: u32) {
    match which {
        Upgrade::Amount => label.pay_amount(count),
        Upgrade::Speed => label.pay_speed(count),
    }
}

/// Takes `count` back out of `which` (the item left the slot).
fn unpay(label: &mut LabelConfig, which: Upgrade, count: u32) {
    match which {
        Upgrade::Amount => label.unpay_amount(count),
        Upgrade::Speed => label.unpay_speed(count),
    }
}

/// Moves `stack` into the player's inventory: matching stacks first, then empty slots, in
/// menu order (vanilla's `moveItemStackTo`). Every changed slot is written into `moved`;
/// answers what did not fit.
fn move_into_inventory(
    mut stack: Stack,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    moved: &mut Vec<(usize, Option<Stack>)>,
) -> Option<Stack> {
    for (index, held) in inventory.iter().enumerate() {
        let Some(held) = held else { continue };
        if held.item != stack.item
            || !same_components(held.components.as_deref(), stack.components.as_deref())
        {
            continue;
        }
        let room = max_of(&stack.item).saturating_sub(held.count);
        if room == 0 {
            continue;
        }
        let add = room.min(stack.count);
        moved.push((
            MENU_SLOTS + index,
            Some(Stack {
                item: held.item.clone(),
                count: held.count + add,
                components: held.components.clone(),
            }),
        ));
        stack.count -= add;
        if stack.count == 0 {
            return None;
        }
    }
    for (index, held) in inventory.iter().enumerate() {
        if held.is_some() {
            continue;
        }
        let place = stack.count.min(max_of(&stack.item));
        moved.push((
            MENU_SLOTS + index,
            Some(Stack {
                item: stack.item.clone(),
                count: place,
                components: stack.components.clone(),
            }),
        ));
        stack.count -= place;
        if stack.count == 0 {
            return None;
        }
    }
    Some(stack)
}

/// Fills the filter grid from one stack: matching entries first, then empty slots.
/// Answers what did not fit.
fn fill_filter(
    label: &mut LabelConfig,
    mut stack: Stack,
    max_of: &dyn Fn(&str) -> u32,
    moved: &mut Vec<(usize, Option<Stack>)>,
) -> u32 {
    let cap = max_of(&stack.item).min(64);
    for (index, entry) in label.entries.iter_mut().enumerate() {
        let Some(held) = entry else { continue };
        if held.item != stack.item
            || !same_components(held.components.as_deref(), stack.components.as_deref())
        {
            continue;
        }
        let room = cap.saturating_sub(held.count);
        if room == 0 {
            continue;
        }
        let add = room.min(stack.count);
        held.count += add;
        stack.count -= add;
        moved.push((
            index,
            Some(Stack {
                item: held.item.clone(),
                count: held.count,
                components: held.components.clone(),
            }),
        ));
        if stack.count == 0 {
            return 0;
        }
    }
    for index in 0..label.entries.len() {
        if label.entries[index].is_some() {
            continue;
        }
        let place = stack.count.min(cap);
        label.entries[index] = Some(FilterEntry {
            item: stack.item.clone(),
            count: place,
            components: stack.components.clone(),
            tag: None,
        });
        moved.push((
            index,
            Some(Stack {
                item: stack.item.clone(),
                count: place,
                components: stack.components.clone(),
            }),
        ));
        stack.count -= place;
        if stack.count == 0 {
            return 0;
        }
    }
    stack.count
}

/// A plain swap of two stacks (`AbstractContainerMenu`'s SWAP branch): each goes where
/// the other was, `None` when both are empty.
fn swapped(target: Option<Stack>, hotbar: Option<Stack>) -> Option<(Option<Stack>, Option<Stack>)> {
    match (target, hotbar) {
        (None, None) => None,
        (target, hotbar) => Some((hotbar, target)),
    }
}

/// Shift-click (`ClickType.QUICK_MOVE`): a whole stack moves between the label's slots and
/// the player's inventory. The label's own slots are the only destinations on the way in -
/// the buttons hold display items and are never moved - and the inventory's matching then
/// empty slots on the way out.
fn quick_move(
    label: &mut LabelConfig,
    target: MenuTarget,
    inventory: &[Option<Stack>],
    max_of: &dyn Fn(&str) -> u32,
    unchanged: Clicked,
) -> Clicked {
    let mut moved = Vec::new();
    match target {
        MenuTarget::Filter(index) => {
            let Some(entry) = label.entries.get_mut(index) else {
                return unchanged;
            };
            let Some(stack) = entry.clone().map(|entry| Stack {
                item: entry.item,
                count: entry.count,
                components: entry.components,
            }) else {
                return unchanged;
            };
            let rest = move_into_inventory(stack, inventory, max_of, &mut moved);
            *entry = rest.clone().map(|stack| FilterEntry {
                item: stack.item,
                count: stack.count,
                components: stack.components,
                tag: None,
            });
            Clicked {
                slot: Some(rest),
                moved,
                ..unchanged
            }
        }
        MenuTarget::Amount | MenuTarget::Speed => {
            let which = match target {
                MenuTarget::Amount => Upgrade::Amount,
                _ => Upgrade::Speed,
            };
            let paid = match which {
                Upgrade::Amount => label.paid_amount,
                Upgrade::Speed => label.paid_speed,
            };
            if paid == 0 {
                return unchanged;
            }
            let stack = Stack {
                item: label.refund_item().to_owned(),
                count: paid,
                components: None,
            };
            let rest = move_into_inventory(stack, inventory, max_of, &mut moved);
            let left = rest.map_or(0, |stack| stack.count);
            unpay(label, which, paid - left);
            Clicked {
                slot: Some(upgrade_view(label, which)),
                moved,
                ..unchanged
            }
        }
        MenuTarget::Inventory(index) => {
            let Some(stack) = inventory.get(index).cloned().flatten() else {
                return unchanged;
            };
            let mut left = stack.count;
            if stack.item == label.refund_item() {
                for which in [Upgrade::Amount, Upgrade::Speed] {
                    let cap = match which {
                        Upgrade::Amount => AMOUNT_UPGRADES,
                        Upgrade::Speed => SPEED_UPGRADES,
                    };
                    // The slot's room is the cap minus what is in effect, not what was
                    // paid: a free upgrade set by the command takes no item.
                    let taken = match which {
                        Upgrade::Amount => label.amount_upgrades,
                        Upgrade::Speed => label.speed_upgrades,
                    };
                    let pay_count = cap.saturating_sub(taken).min(left);
                    if pay_count == 0 {
                        continue;
                    }
                    pay(label, which, pay_count);
                    left -= pay_count;
                    let index = match which {
                        Upgrade::Amount => MENU_AMOUNT_SLOT,
                        Upgrade::Speed => MENU_SPEED_SLOT,
                    };
                    moved.push((index, upgrade_view(label, which)));
                }
            } else {
                left = fill_filter(
                    label,
                    Stack {
                        item: stack.item.clone(),
                        count: left,
                        components: stack.components.clone(),
                    },
                    max_of,
                    &mut moved,
                );
            }
            if left == stack.count {
                return unchanged;
            }
            Clicked {
                slot: Some((left > 0).then_some(Stack {
                    item: stack.item,
                    count: left,
                    components: stack.components,
                })),
                moved,
                ..unchanged
            }
        }
        _ => unchanged,
    }
}

/// A number-key click (`ClickType.SWAP`): the clicked slot and hotbar slot `button` trade
/// places. `button` is the hotbar index (0..9); the offhand key (40) is not carried, as
/// this chest menu has no offhand slot. An upgrade slot only takes the label's own item,
/// and refuses a stack larger than its cap instead of splitting it.
fn swap(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    cursor: Option<Stack>,
    inventory: &[Option<Stack>],
    unchanged: Clicked,
) -> Clicked {
    let Some(hotbar) = hotbar_index(button) else {
        return unchanged;
    };
    let hotbar_stack = inventory.get(hotbar - MENU_SLOTS).cloned().flatten();
    match target {
        MenuTarget::Filter(index) => {
            let Some(entry) = label.entries.get_mut(index) else {
                return unchanged;
            };
            let current = entry.clone().map(|entry| Stack {
                item: entry.item,
                count: entry.count,
                components: entry.components,
            });
            let Some((now, hotbar_after)) = swapped(current.clone(), hotbar_stack.clone()) else {
                return unchanged;
            };
            if now == current && hotbar_after == hotbar_stack {
                return unchanged;
            }
            *entry = now.clone().map(|stack| FilterEntry {
                item: stack.item,
                count: stack.count,
                components: stack.components,
                tag: None,
            });
            Clicked {
                slot: Some(now),
                moved: vec![(hotbar, hotbar_after)],
                ..unchanged
            }
        }
        MenuTarget::Amount | MenuTarget::Speed => {
            let which = match target {
                MenuTarget::Amount => Upgrade::Amount,
                _ => Upgrade::Speed,
            };
            let cap = match which {
                Upgrade::Amount => AMOUNT_UPGRADES,
                Upgrade::Speed => SPEED_UPGRADES,
            };
            if hotbar_stack
                .as_ref()
                .is_some_and(|stack| stack.item != label.refund_item() || stack.count > cap)
            {
                return unchanged;
            }
            let current = upgrade_view(label, which);
            let Some((now, hotbar_after)) = swapped(current.clone(), hotbar_stack.clone()) else {
                return unchanged;
            };
            if now == current && hotbar_after == hotbar_stack {
                return unchanged;
            }
            let paid = current.map_or(0, |stack| stack.count);
            let now_paid = now.as_ref().map_or(0, |stack| stack.count);
            if now_paid > paid {
                pay(label, which, now_paid - paid);
            } else {
                unpay(label, which, paid - now_paid);
            }
            Clicked {
                slot: Some(now),
                moved: vec![(hotbar, hotbar_after)],
                ..unchanged
            }
        }
        MenuTarget::Inventory(index) => {
            let Some(current) = inventory.get(index).cloned().flatten() else {
                return unchanged;
            };
            let Some((now, hotbar_after)) = swapped(Some(current), hotbar_stack) else {
                return unchanged;
            };
            Clicked {
                slot: Some(now),
                moved: vec![(hotbar, hotbar_after)],
                ..unchanged
            }
        }
        MenuTarget::Outside => {
            let Some(carried) = cursor else {
                return unchanged;
            };
            let Some((now, hotbar_after)) = swapped(Some(carried), hotbar_stack) else {
                return unchanged;
            };
            Clicked {
                cursor: now,
                moved: vec![(hotbar, hotbar_after)],
                ..unchanged
            }
        }
        _ => unchanged,
    }
}

/// A drop (`ClickType.THROW`): one item (button 0) or the whole stack (button 1) leaves
/// the clicked slot, or the cursor outside the menu, and is thrown into the world by the
/// caller.
fn throw(
    label: &mut LabelConfig,
    target: MenuTarget,
    button: i32,
    cursor: Option<Stack>,
    slot_stack: Option<Stack>,
    unchanged: Clicked,
) -> Clicked {
    // Vanilla's THROW arm needs an empty cursor (`AbstractContainerMenu.doClick`;
    // both of the pin's menu engines check `carried.is_none()`): while a stack is
    // carried, a drop over a menu slot moves nothing. Outside the menu the
    // carried stack itself is what drops.
    if cursor.is_some() && !matches!(target, MenuTarget::Outside) {
        return unchanged;
    }
    let all = button != 0;
    let take = |stack: &Stack| if all { stack.count } else { 1 };
    let left = |stack: &Stack, count: u32| {
        (stack.count > count).then(|| Stack {
            item: stack.item.clone(),
            count: stack.count - count,
            components: stack.components.clone(),
        })
    };
    let dropped = |stack: &Stack, count: u32| Stack {
        item: stack.item.clone(),
        count,
        components: stack.components.clone(),
    };
    match target {
        MenuTarget::Filter(index) => {
            let Some(entry) = label.entries.get_mut(index) else {
                return unchanged;
            };
            let Some(stack) = entry.clone().map(|entry| Stack {
                item: entry.item,
                count: entry.count,
                components: entry.components,
            }) else {
                return unchanged;
            };
            let count = take(&stack);
            let after = left(&stack, count);
            *entry = after.clone().map(|stack| FilterEntry {
                item: stack.item,
                count: stack.count,
                components: stack.components,
                tag: None,
            });
            Clicked {
                slot: Some(after),
                dropped: vec![dropped(&stack, count)],
                ..unchanged
            }
        }
        MenuTarget::Amount | MenuTarget::Speed => {
            let which = match target {
                MenuTarget::Amount => Upgrade::Amount,
                _ => Upgrade::Speed,
            };
            let Some(stack) = upgrade_view(label, which) else {
                return unchanged;
            };
            let count = take(&stack);
            unpay(label, which, count);
            Clicked {
                slot: Some(upgrade_view(label, which)),
                dropped: vec![dropped(&stack, count)],
                ..unchanged
            }
        }
        MenuTarget::Inventory(_) => {
            let Some(stack) = slot_stack else {
                return unchanged;
            };
            let count = take(&stack);
            Clicked {
                slot: Some(left(&stack, count)),
                dropped: vec![dropped(&stack, count)],
                ..unchanged
            }
        }
        MenuTarget::Outside => {
            let Some(stack) = cursor else {
                return unchanged;
            };
            let count = take(&stack);
            Clicked {
                cursor: left(&stack, count),
                dropped: vec![dropped(&stack, count)],
                ..unchanged
            }
        }
        _ => unchanged,
    }
}

/// `/transfer_labels …`: what a player asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `/transfer_labels list [page]`: one page of the level's labels (1-based; the first
    /// page when no number is given). A level can hold any number of labels, so a single
    /// invocation never prints them all.
    List {
        page: usize,
    },
    Info {
        key: LabelKey,
    },
    Filter {
        key: LabelKey,
        mode: FilterMode,
    },
    Kind {
        key: LabelKey,
        kind: FilterKind,
    },
    Entry {
        key: LabelKey,
        slot: usize,
        item: String,
        count: u32,
    },
    Clear {
        key: LabelKey,
        slot: usize,
    },
    /// `/transfer_labels step <x> <y> <z> <face> <slot> <by>`: add `by` to one
    /// entry's count (a wheel notch over the slot sends it), keeping every
    /// other part of the entry - its components and its tag extra too.
    Step {
        key: LabelKey,
        slot: usize,
        by: i32,
    },
    Amount {
        key: LabelKey,
        amount: u32,
    },
    Speed {
        key: LabelKey,
        speed: u32,
    },
    Remove {
        key: LabelKey,
    },
}

impl Command {
    /// The command `words` spell, or the reason it spells none.
    pub fn parse(words: &[&str]) -> Result<Command, String> {
        let (name, rest) = words.split_first().ok_or_else(usage)?;
        if *name != "transfer_labels" {
            return Err(usage());
        }
        let (sub, rest) = rest.split_first().ok_or_else(usage)?;
        match *sub {
            "list" => {
                let page = match rest.first() {
                    Some(number) => {
                        number
                            .parse::<usize>()
                            .ok()
                            .filter(|page| *page > 0)
                            .ok_or_else(usage)?
                            - 1
                    }
                    None => 0,
                };
                if rest.len() > 1 {
                    return Err(usage());
                }
                Ok(Command::List { page })
            }
            "info" => Ok(Command::Info {
                key: key_from(rest)?,
            }),
            "remove" => Ok(Command::Remove {
                key: key_from(rest)?,
            }),
            "filter" => {
                let (key, rest) = key_and_rest(rest)?;
                let mode = rest.first().and_then(|name| FilterMode::parse(name));
                Ok(Command::Filter {
                    key,
                    mode: mode.ok_or_else(|| usage_or("whitelist|blacklist"))?,
                })
            }
            "type" => {
                let (key, rest) = key_and_rest(rest)?;
                let kind = rest.first().and_then(|name| FilterKind::parse(name));
                Ok(Command::Kind {
                    key,
                    kind: kind.ok_or_else(|| usage_or("normal|regulating|mod|tag|exact_count"))?,
                })
            }
            "entry" => {
                let (key, rest) = key_and_rest(rest)?;
                let (slot, rest) = rest.split_first().ok_or_else(usage)?;
                let slot: usize = slot.parse().map_err(|_| usage())?;
                if slot >= FILTER_SLOTS {
                    return Err(usage_or(&format!(
                        "a filter slot is 0..{}",
                        FILTER_SLOTS - 1
                    )));
                }
                let (item, rest) = rest.split_first().ok_or_else(usage)?;
                if !item.contains(':') {
                    return Err(usage_or("an item id is namespace:name"));
                }
                let count = match rest.first() {
                    Some(count) => count.parse().map_err(|_| usage())?,
                    None => 1,
                };
                Ok(Command::Entry {
                    key,
                    slot,
                    item: (*item).to_owned(),
                    count,
                })
            }
            "clear" => {
                let (key, rest) = key_and_rest(rest)?;
                let (slot, _) = rest.split_first().ok_or_else(usage)?;
                let slot: usize = slot.parse().map_err(|_| usage())?;
                if slot >= FILTER_SLOTS {
                    return Err(usage_or(&format!(
                        "a filter slot is 0..{}",
                        FILTER_SLOTS - 1
                    )));
                }
                Ok(Command::Clear { key, slot })
            }
            "step" => {
                let (key, rest) = key_and_rest(rest)?;
                let (slot, rest) = rest.split_first().ok_or_else(usage)?;
                let slot: usize = slot.parse().map_err(|_| usage())?;
                if slot >= FILTER_SLOTS {
                    return Err(usage_or(&format!(
                        "a filter slot is 0..{}",
                        FILTER_SLOTS - 1
                    )));
                }
                let (by, rest) = rest.split_first().ok_or_else(usage)?;
                let by: i32 = by.parse().map_err(|_| usage())?;
                if !rest.is_empty() {
                    return Err(usage());
                }
                Ok(Command::Step { key, slot, by })
            }
            "amount" => {
                let (key, rest) = key_and_rest(rest)?;
                let (amount, _) = rest.split_first().ok_or_else(usage)?;
                Ok(Command::Amount {
                    key,
                    amount: amount.parse().map_err(|_| usage())?,
                })
            }
            "speed" => {
                let (key, rest) = key_and_rest(rest)?;
                let (speed, _) = rest.split_first().ok_or_else(usage)?;
                Ok(Command::Speed {
                    key,
                    speed: speed.parse().map_err(|_| usage())?,
                })
            }
            _ => Err(usage()),
        }
    }
}

/// `/transfer_labels …`, the line every refusal repeats.
fn usage() -> String {
    "usage: /transfer_labels list|info|remove <x> <y> <z> <face>; \
     filter|type|amount|speed <x> <y> <z> <face> <value>; \
     entry <x> <y> <z> <face> <slot> <item> [count]; clear <x> <y> <z> <face> <slot>; \
     step <x> <y> <z> <face> <slot> <by>"
        .to_owned()
}

fn usage_or(what: &str) -> String {
    format!("{}; {what}", usage())
}

/// The key four words spell.
fn key_from(words: &[&str]) -> Result<LabelKey, String> {
    let mut rest = words.iter();
    let x = rest.next().and_then(|word| word.parse().ok());
    let y = rest.next().and_then(|word| word.parse().ok());
    let z = rest.next().and_then(|word| word.parse().ok());
    let face = rest.next().and_then(|word| Face::parse(word));
    match (x, y, z, face) {
        (Some(x), Some(y), Some(z), Some(face)) => Ok(LabelKey {
            pos: [x, y, z],
            face,
        }),
        _ => Err(usage()),
    }
}

/// The key four words spell, and what follows it.
fn key_and_rest<'a>(words: &'a [&'a str]) -> Result<(LabelKey, &'a [&'a str]), String> {
    if words.len() < 5 {
        return Err(usage());
    }
    Ok((key_from(words)?, &words[4..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> LabelConfig {
        LabelConfig::default()
    }

    fn entry(item: &str, count: u32) -> Option<FilterEntry> {
        Some(FilterEntry {
            item: item.to_owned(),
            count,
            components: None,
            tag: None,
        })
    }

    /// An entry that carries a tag extra: the tag a bucket click keeps.
    fn tagged_entry(item: &str, count: u32, tag: &str) -> Option<FilterEntry> {
        Some(FilterEntry {
            item: item.to_owned(),
            count,
            components: None,
            tag: Some(tag.to_owned()),
        })
    }

    /// An entry that carries a component token: it names that exact stack.
    fn named_entry(item: &str, count: u32, components: &str) -> Option<FilterEntry> {
        Some(FilterEntry {
            item: item.to_owned(),
            count,
            components: Some(components.to_owned()),
            tag: None,
        })
    }

    fn slot(item: &str, count: u32) -> Slot {
        Slot {
            item: item.to_owned(),
            count,
            can_take: true,
            components: None,
        }
    }

    /// A source slot holding a stack with a component token.
    fn named_slot(item: &str, count: u32, components: &str) -> Slot {
        Slot {
            item: item.to_owned(),
            count,
            can_take: true,
            components: Some(components.to_owned()),
        }
    }

    // --- rate and quantity (LabelInstance.getSpeed / getAmount) ---

    #[test]
    fn a_fresh_label_moves_one_item_every_twenty_ticks() {
        let label = config();
        assert_eq!(
            label.interval_ticks(),
            20,
            "no speed upgrade: the base 20 ticks"
        );
        assert_eq!(label.transfer_amount(), 1, "no amount upgrade: one item");
    }

    #[test]
    fn speed_upgrades_halve_the_interval_integer_divided() {
        let mut label = config();
        label.speed_upgrades = 1;
        assert_eq!(
            label.interval_ticks(),
            20,
            "min(1,38)/2 = 0, so still 20 ticks"
        );
        label.speed_upgrades = 2;
        assert_eq!(label.interval_ticks(), 19, "min(2,38)/2 = 1");
        label.speed_upgrades = 38;
        assert_eq!(
            label.interval_ticks(),
            1,
            "min(38,38)/2 = 19, so every tick"
        );
        label.speed_upgrades = 63;
        assert_eq!(label.interval_ticks(), 1, "clamped at 38 upgrades");
    }

    #[test]
    fn amount_upgrades_add_one_item_each_up_to_sixty_four() {
        let mut label = config();
        label.amount_upgrades = 63;
        assert_eq!(label.transfer_amount(), 64, "1 + 63");
        label.amount_upgrades = 100;
        assert_eq!(label.transfer_amount(), 64, "clamped at 63 upgrades");
    }

    #[test]
    fn a_label_is_due_on_the_multiples_of_its_interval() {
        let label = config();
        assert!(label.is_due(0));
        assert!(!label.is_due(1));
        assert!(label.is_due(20));
        assert!(label.is_due(2000));
        assert!(!label.is_due(2001));
        let mut fast = config();
        fast.speed_upgrades = 38;
        assert!(fast.is_due(1), "an interval of one tick is due every tick");
    }

    // --- the filter (ItemFilter.passesFilter) ---

    #[test]
    fn a_fresh_label_is_a_blacklist_that_passes_everything() {
        let label = config();
        assert_eq!(label.mode, FilterMode::Blacklist);
        assert_eq!(label.kind, FilterKind::Normal);
        assert!(label.passes_filter("minecraft:cobblestone"));
        assert!(label.passes_filter("minecraft:dirt"));
    }

    #[test]
    fn a_whitelist_passes_only_its_entries() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:cobblestone", 1);
        assert!(label.passes_filter("minecraft:cobblestone"));
        assert!(!label.passes_filter("minecraft:dirt"));
    }

    #[test]
    fn an_empty_whitelist_passes_nothing() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        assert!(
            !label.passes_filter("minecraft:cobblestone"),
            "no entry matches, and a whitelist wants a match"
        );
    }

    #[test]
    fn a_blacklist_rejects_its_entries() {
        let mut label = config();
        label.entries[2] = entry("minecraft:cobblestone", 1);
        assert!(!label.passes_filter("minecraft:cobblestone"));
        assert!(label.passes_filter("minecraft:dirt"));
    }

    // --- the tag filter (ItemFilter.passesFilter, FilterType.TAG) ---

    #[test]
    fn a_tag_entry_matches_every_item_in_its_tag() {
        let mut label = config();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:logs", 1);
        let in_logs =
            |item: &str, tag: &str| item == "minecraft:oak_log" && tag == "minecraft:logs";
        assert!(label.passes_filter_where("minecraft:oak_log", &in_logs));
        assert!(!label.passes_filter_where("minecraft:oak_planks", &in_logs));
    }

    #[test]
    fn a_tag_entry_that_matches_nothing_moves_nothing_twice() {
        let mut label = config();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:planks", 1);
        let source = vec![slot("minecraft:oak_log", 8)];
        // The second activation is the same answer: the filter is not vacuous.
        assert_eq!(label.plan_where(&source, &[], &|_, _| false), None);
        assert_eq!(label.plan_where(&source, &[], &|_, _| false), None);
    }

    #[test]
    fn a_blacklist_tag_entry_refuses_the_tagged_item() {
        let mut label = config();
        label.kind = FilterKind::Tag;
        label.entries[0] = entry("minecraft:logs", 1);
        let in_logs =
            |item: &str, tag: &str| item == "minecraft:oak_log" && tag == "minecraft:logs";
        assert!(!label.passes_filter_where("minecraft:oak_log", &in_logs));
        assert!(label.passes_filter_where("minecraft:dirt", &in_logs));
    }

    #[test]
    fn a_tag_filter_plans_the_first_tagged_source_slot() {
        let mut label = config();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:logs", 1);
        let source = vec![slot("minecraft:dirt", 64), slot("minecraft:oak_log", 5)];
        let plan = label
            .plan_where(&source, &[], &|item, _| item == "minecraft:oak_log")
            .expect("the log is a member");
        assert_eq!(plan.item, "minecraft:oak_log");
        assert_eq!(plan.amount, 1, "one item an operation at amount 0");
    }

    #[test]
    fn the_tag_kind_is_named_and_the_command_sets_it() {
        assert_eq!(FilterKind::Tag.name(), "tag");
        assert_eq!(FilterKind::parse("tag"), Some(FilterKind::Tag));
        let command = Command::parse(&words("transfer_labels type 10 64 -3 up tag"));
        assert!(
            matches!(
                command,
                Ok(Command::Kind {
                    kind: FilterKind::Tag,
                    ..
                })
            ),
            "{command:?}"
        );
    }

    #[test]
    fn a_kind_button_click_on_the_tag_kind_keeps_it_for_the_scroll() {
        let mut label = menu_label();
        label.kind = FilterKind::Tag;
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            label.kind,
            FilterKind::Tag,
            "the kind button scrolls the tag extra; another kind is set by the command"
        );
    }

    // --- the menu's clone, quick-craft and pickup-all click modes ---

    /// A 36-slot player inventory with `stacks` at the given indices.
    fn inventory(stacks: &[(usize, Option<Stack>)]) -> Vec<Option<Stack>> {
        let mut slots = vec![None; MENU_INVENTORY_SLOTS];
        for (index, stack) in stacks {
            slots[*index] = stack.clone();
        }
        slots
    }

    #[test]
    fn a_middle_click_in_creative_clones_the_clicked_stack_at_full_size() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:stone", 4);
        let mut state = ClickState::new(true);
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Filter(0),
            2,
            CLONE,
            None,
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        let cloned = clicked.cursor.as_ref().expect("the middle click cloned");
        assert_eq!(cloned.count, 64, "the pin's CLONE fills the cursor");
        assert_eq!(cloned.item, "minecraft:stone");
        assert_eq!(
            label.entries[0].as_ref().map(|entry| entry.count),
            Some(4),
            "the slot keeps its stack: a clone is a copy"
        );

        // Without infinite materials nothing is cloned.
        let mut survival = menu_label();
        survival.entries[0] = entry("minecraft:stone", 4);
        let mut state = ClickState::default();
        let clicked = click_menu_state(
            &mut survival,
            MenuTarget::Filter(0),
            2,
            CLONE,
            None,
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(clicked.cursor, None);

        // A cursor that already holds a stack is left alone.
        let mut state = ClickState::new(true);
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Filter(0),
            2,
            CLONE,
            held("minecraft:dirt", 2),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(
            clicked.cursor.map(|stack| stack.item),
            Some("minecraft:dirt".to_owned())
        );
    }

    #[test]
    fn a_double_click_gathers_every_matching_stack_into_the_cursor() {
        let mut label = menu_label();
        label.entries[1] = entry("minecraft:stone", 4);
        let slots = inventory(&[(0, held("minecraft:stone", 3))]);
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP_ALL,
            held("minecraft:stone", 4),
            None,
            &slots,
            &|_| 64,
            &mut ClickState::default(),
        );
        let gathered = clicked.cursor.as_ref().expect("the gather kept the stack");
        assert_eq!(gathered.count, 11, "4 + 4 + 3");
        assert_eq!(label.entries[1], None);
        assert_eq!(clicked.moved, vec![(MENU_SLOTS, None)]);

        // A clicked slot that holds a stack stops the gather.
        let mut held_label = menu_label();
        held_label.entries[1] = entry("minecraft:stone", 4);
        let clicked = click_menu_state(
            &mut held_label,
            MenuTarget::Filter(1),
            0,
            PICKUP_ALL,
            held("minecraft:stone", 4),
            None,
            &[],
            &|_| 64,
            &mut ClickState::default(),
        );
        assert_eq!(clicked.cursor, held("minecraft:stone", 4));
        assert_eq!(held_label.entries[1], entry("minecraft:stone", 4));

        // The cursor's limit caps the gather and leaves the rest in the slot.
        let mut capped = menu_label();
        capped.entries[1] = entry("minecraft:stone", 4);
        let clicked = click_menu_state(
            &mut capped,
            MenuTarget::Filter(0),
            0,
            PICKUP_ALL,
            held("minecraft:stone", 62),
            None,
            &[],
            &|_| 64,
            &mut ClickState::default(),
        );
        let capped_cursor = clicked.cursor.as_ref().expect("the cursor stayed");
        assert_eq!(capped_cursor.count, 64);
        assert_eq!(capped.entries[1].as_ref().map(|entry| entry.count), Some(2));
    }

    #[test]
    fn a_drag_spreads_the_cursor_stack_evenly_over_the_slots_it_crossed() {
        let mut label = menu_label();
        let mut state = ClickState::default();
        let cursor = held("minecraft:stone", 6);
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            0,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        let started = state.drag.as_ref().expect("a drag started");
        assert_eq!(started.kind, 0, "the left drag is the split kind");
        assert!(started.slots.is_empty());
        for index in [2usize, 3, 4] {
            click_menu_state(
                &mut label,
                MenuTarget::Filter(index),
                1,
                QUICK_CRAFT,
                cursor.clone(),
                None,
                &[],
                &|_| 64,
                &mut state,
            );
        }
        assert_eq!(
            state.drag.as_ref().map(|drag| drag.slots.clone()),
            Some(vec![2, 3, 4])
        );
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Outside,
            2,
            QUICK_CRAFT,
            cursor,
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(clicked.cursor, None, "six over three slots spread exactly");
        for index in [2usize, 3, 4] {
            assert_eq!(
                label.entries[index].as_ref().map(|entry| entry.count),
                Some(2),
                "slot {index}"
            );
        }
        assert_eq!(state.drag, None, "the end drops the drag");
    }

    #[test]
    fn a_greedy_drag_puts_one_in_each_slot_and_a_clone_drag_needs_infinite_materials() {
        let cursor = held("minecraft:stone", 6);
        // Kind 1 (greedy): one each, the rest stays on the cursor.
        let mut label = menu_label();
        let mut state = ClickState::default();
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            4,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        for index in [0usize, 1, 2] {
            click_menu_state(
                &mut label,
                MenuTarget::Filter(index),
                5,
                QUICK_CRAFT,
                cursor.clone(),
                None,
                &[],
                &|_| 64,
                &mut state,
            );
        }
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Outside,
            6,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        let rest = clicked.cursor.as_ref().expect("the rest stayed");
        assert_eq!(rest.count, 3, "three slots took one each");
        assert_eq!(label.entries[0].as_ref().map(|entry| entry.count), Some(1));

        // Kind 2 (clone): refused without infinite materials, fills with them.
        let mut label = menu_label();
        let mut state = ClickState::default();
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            8,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(state.drag, None);
        let mut state = ClickState::new(true);
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            8,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        for index in [0usize, 1] {
            click_menu_state(
                &mut label,
                MenuTarget::Filter(index),
                9,
                QUICK_CRAFT,
                cursor.clone(),
                None,
                &[],
                &|_| 64,
                &mut state,
            );
        }
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Outside,
            10,
            QUICK_CRAFT,
            cursor,
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(
            label.entries[0].as_ref().map(|entry| entry.count),
            Some(64),
            "a clone drag fills the slot"
        );
        assert_eq!(label.entries[1].as_ref().map(|entry| entry.count), Some(64));
        assert_eq!(clicked.cursor, None);
    }

    #[test]
    fn a_drag_skips_a_slot_that_refuses_the_stack_and_one_slot_is_a_click() {
        let cursor = held("minecraft:stone", 6);
        // An upgrade slot takes only the label's own item.
        let mut label = menu_label();
        let mut state = ClickState::default();
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            0,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        click_menu_state(
            &mut label,
            MenuTarget::Amount,
            1,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert!(
            state
                .drag
                .as_ref()
                .is_some_and(|drag| drag.slots.is_empty())
        );

        // A drag that ends on one slot is a plain click: the cursor empties into it.
        let mut label = menu_label();
        let mut state = ClickState::default();
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            0,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        click_menu_state(
            &mut label,
            MenuTarget::Filter(2),
            1,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Outside,
            2,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(clicked.cursor, None);
        assert_eq!(label.entries[2].as_ref().map(|entry| entry.count), Some(6));

        // A drag into the player's inventory writes those slots through `moved`.
        let mut label = menu_label();
        let mut state = ClickState::default();
        click_menu_state(
            &mut label,
            MenuTarget::Outside,
            0,
            QUICK_CRAFT,
            cursor.clone(),
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        for index in [0usize, 1] {
            click_menu_state(
                &mut label,
                MenuTarget::Inventory(index),
                1,
                QUICK_CRAFT,
                cursor.clone(),
                None,
                &[],
                &|_| 64,
                &mut state,
            );
        }
        let clicked = click_menu_state(
            &mut label,
            MenuTarget::Outside,
            2,
            QUICK_CRAFT,
            cursor,
            None,
            &[],
            &|_| 64,
            &mut state,
        );
        assert_eq!(clicked.moved.len(), 2);
        assert_eq!(clicked.moved[0].0, MENU_SLOTS);
        assert_eq!(clicked.moved[1].0, MENU_SLOTS + 1);
        assert_eq!(
            clicked.moved[0].1.as_ref().map(|stack| stack.count),
            Some(3)
        );
        assert_eq!(
            clicked.moved[1].1.as_ref().map(|stack| stack.count),
            Some(3)
        );
    }

    // --- the tag extra a bucket entry carries (FluidTagFilterExtra) ---

    #[test]
    fn a_bucket_click_keeps_the_fluids_first_tag_beside_its_fluid() {
        let cursor = Stack {
            item: "minecraft:lava_bucket".to_owned(),
            count: 1,
            components: None,
        };
        let held = Some(("minecraft:lava".to_owned(), 1000));
        let mut filter = None;
        click_fluid_filter(&mut filter, Some(&cursor), held.clone(), Some("c:lava"));
        let filter = filter.expect("the bucket named its fluid");
        assert_eq!(filter.item, "minecraft:lava");
        assert_eq!(filter.count, 1000, "a bucket is 1000 mB");
        assert_eq!(
            filter.tag.as_deref(),
            Some("c:lava"),
            "the fluid's first tag"
        );
        // A fluid with no tag keeps no tag; an empty cursor clears both.
        let mut untagged = None;
        click_fluid_filter(&mut untagged, Some(&cursor), held, None);
        assert_eq!(untagged.expect("the fluid was named").tag, None);
        let mut cleared = Some(filter);
        click_fluid_filter(&mut cleared, None, None, Some("c:lava"));
        assert_eq!(cleared, None, "an empty cursor clears the slot and its tag");
    }

    #[test]
    fn a_number_key_names_the_hotbar_buckets_fluid_in_the_hovered_slot() {
        // The hovered slot takes the hotbar stack's fluid even when it already
        // names another fluid: a number key writes that slot, not the first
        // empty one (the shift move's rule).
        let mut filter = entry("minecraft:water", 1000);
        number_key_fluid_filter(
            &mut filter,
            Some(("minecraft:lava".to_owned(), 1000)),
            Some("c:lava"),
        );
        let filter = filter.expect("the bucket named its fluid");
        assert_eq!(filter.item, "minecraft:lava");
        assert_eq!(filter.count, 1000, "a bucket is 1000 mB");
        assert_eq!(
            filter.tag.as_deref(),
            Some("c:lava"),
            "the fluid's first tag"
        );
        // A hotbar stack that holds no fluid stores the empty FluidStack.
        let mut filled = Some(filter);
        number_key_fluid_filter(&mut filled, None, None);
        assert_eq!(filled, None, "a stack with no fluid clears the slot");
    }

    #[test]
    fn a_tag_entry_asks_the_tag_beside_its_fluid_before_the_name_it_holds() {
        let mut label = config();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = tagged_entry("minecraft:lava", 1000, "c:lava");
        let in_tags = |item: &str, tag: &str| item == "minecraft:lava" && tag == "c:lava";
        assert!(
            label.passes_filter_where("minecraft:lava", &in_tags),
            "the entry's own tag is what matched"
        );
        // The same entry without its tag asks the name it holds - here the fluid
        // id, which is not the tag - so nothing matches.
        label.entries[0] = entry("minecraft:lava", 1000);
        assert!(!label.passes_filter_where("minecraft:lava", &in_tags));
    }

    #[test]
    fn a_saved_tag_reads_back_and_an_old_text_keeps_reading() {
        let mut label = config();
        label.entries[3] = tagged_entry("minecraft:lava", 1000, "c:lava");
        let text = label.encode();
        assert_eq!(LabelConfig::decode(&text), Some(label));
        // A text written before the tag extra existed has no tag line.
        let old =
            "mode=blacklist\nkind=tag\nflow=fluid_extract\namount=9\nslot0=minecraft:lava,1000";
        let old = LabelConfig::decode(old).expect("the old text reads");
        assert_eq!(
            old.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            None
        );
    }

    // --- the item tag extra a grid entry keeps (TagFilterExtra.initTag) ---

    #[test]
    fn a_menu_stack_keeps_one_of_its_items_tags_beside_the_entry() {
        let mut label = menu_label();
        let before = label.clone();
        click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            held("minecraft:oak_log", 1),
            None,
            &[],
            &|_| 64,
        );
        keep_item_tags(&before, &mut label, &|item| {
            (item == "minecraft:oak_log").then(|| "minecraft:logs".to_owned())
        });
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:logs"),
            "the stack's own first tag, as initTag keeps it"
        );
    }

    #[test]
    fn an_entry_the_click_cleared_keeps_no_tag() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:oak_log", 1, "minecraft:logs");
        let before = label.clone();
        click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        keep_item_tags(&before, &mut label, &|_| {
            panic!("a cleared entry asks for no tag")
        });
        assert_eq!(label.entries[0], None);
    }

    #[test]
    fn a_click_that_changes_no_entry_asks_for_no_tag() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:oak_log", 1, "minecraft:logs");
        let before = label.clone();
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        keep_item_tags(&before, &mut label, &|_| panic!("no entry changed"));
    }

    #[test]
    fn a_retagged_entry_matches_the_members_of_its_tag() {
        let mut label = menu_label();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        let before = label.clone();
        click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            held("minecraft:oak_log", 1),
            None,
            &[],
            &|_| 64,
        );
        keep_item_tags(&before, &mut label, &|_| Some("minecraft:logs".to_owned()));
        let member =
            |item: &str, tag: &str| item == "minecraft:birch_log" && tag == "minecraft:logs";
        assert_eq!(
            label.plan_where(&[slot("minecraft:birch_log", 4)], &[], &member),
            Some(Plan {
                item: "minecraft:birch_log".to_owned(),
                amount: 1,
                components: None,
            }),
            "a member of the entry's kept tag is what moves"
        );
        assert_eq!(
            label.plan_where(&[slot("minecraft:stone", 4)], &[], &member),
            None,
            "an item outside the tag moves nothing"
        );
    }

    // --- the tag extra's scroll (TagFilterExtra.nextTag / previousTag) ---

    /// A tag list as the caller's read answers it, in the game's order.
    fn tag_list(tags: &[&str]) -> Option<Vec<String>> {
        Some(tags.iter().map(|tag| (*tag).to_owned()).collect())
    }

    const OAK_TAGS: [&str; 3] = [
        "minecraft:completes_find_tree_tutorial",
        "minecraft:logs",
        "minecraft:oak_logs",
    ];

    #[test]
    fn a_tag_entry_scrolls_to_the_next_tag_of_its_item() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry(
            "minecraft:oak_log",
            1,
            "minecraft:completes_find_tree_tutorial",
        );
        scroll_tags(&mut label, TagScroll::Next, &|item| {
            assert_eq!(item, "minecraft:oak_log");
            tag_list(&OAK_TAGS)
        });
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:logs"),
            "the tag after the kept one"
        );
    }

    #[test]
    fn a_tag_scroll_wraps_at_the_last_and_at_the_first() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:oak_log", 1, "minecraft:oak_logs");
        scroll_tags(&mut label, TagScroll::Next, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:completes_find_tree_tutorial"),
            "the next after the last wraps to the first"
        );
        scroll_tags(&mut label, TagScroll::Previous, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:oak_logs"),
            "the previous before the first wraps to the last"
        );
    }

    #[test]
    fn a_scroll_from_no_tag_starts_at_the_first_or_the_last() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:oak_log", 1);
        scroll_tags(&mut label, TagScroll::Next, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:completes_find_tree_tutorial")
        );
        label.entries[0].as_mut().unwrap().tag = None;
        scroll_tags(&mut label, TagScroll::Previous, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:oak_logs")
        );
    }

    #[test]
    fn a_tag_that_is_not_in_the_list_reads_as_the_first_or_the_last() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:oak_log", 1, "minecraft:gone");
        scroll_tags(&mut label, TagScroll::Next, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:completes_find_tree_tutorial")
        );
        label.entries[0].as_mut().unwrap().tag = Some("minecraft:gone".to_owned());
        scroll_tags(&mut label, TagScroll::Previous, &|_| tag_list(&OAK_TAGS));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:oak_logs")
        );
    }

    #[test]
    fn an_item_with_no_tags_keeps_no_tag() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:stone", 1, "minecraft:logs");
        scroll_tags(&mut label, TagScroll::Next, &|_| tag_list(&[]));
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            None,
            "upstream sets the extra to null for an item with no tags"
        );
    }

    #[test]
    fn an_unavailable_tag_answer_leaves_the_entry_as_it_was() {
        let mut label = menu_label();
        label.entries[0] = tagged_entry("minecraft:oak_log", 1, "minecraft:logs");
        scroll_tags(&mut label, TagScroll::Next, &|_| None);
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.tag.as_deref()),
            Some("minecraft:logs"),
            "an unloaded tag service is never a reason to erase a saved tag"
        );
    }

    #[test]
    fn one_scroll_reads_each_distinct_item_once() {
        let reads = std::cell::Cell::new(0);
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:oak_log", 1);
        label.entries[1] = entry("minecraft:oak_log", 1);
        label.entries[2] = entry("minecraft:birch_log", 1);
        scroll_tags(&mut label, TagScroll::Next, &|_| {
            reads.set(reads.get() + 1);
            tag_list(&OAK_TAGS)
        });
        assert_eq!(
            reads.get(),
            2,
            "two entries of one item share one read (each call walks every tag)"
        );
    }

    #[test]
    fn a_scrolled_entry_matches_the_members_of_its_new_tag() {
        let mut label = menu_label();
        label.kind = FilterKind::Tag;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = tagged_entry(
            "minecraft:oak_log",
            1,
            "minecraft:completes_find_tree_tutorial",
        );
        scroll_tags(&mut label, TagScroll::Next, &|_| tag_list(&OAK_TAGS));
        let in_tags = |item: &str, tag: &str| match tag {
            "minecraft:completes_find_tree_tutorial" => item == "minecraft:oak_leaves",
            "minecraft:logs" => item == "minecraft:oak_wood",
            _ => false,
        };
        assert!(
            label.passes_filter_where("minecraft:oak_wood", &in_tags),
            "a member of the new tag matches"
        );
        assert!(
            !label.passes_filter_where("minecraft:oak_leaves", &in_tags),
            "a member only of the old tag does not"
        );
    }

    #[test]
    fn a_mod_filter_matches_the_namespace() {
        let mut label = config();
        label.kind = FilterKind::Mod;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:stone", 1);
        assert!(
            label.passes_filter("minecraft:cobblestone"),
            "same namespace"
        );
        assert!(!label.passes_filter("transfer_labels:itemstack_extract_transfer_label"));
    }

    #[test]
    fn a_regulating_filter_still_matches_by_item() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:cobblestone", 8);
        assert!(
            label.passes_filter("minecraft:cobblestone"),
            "the entry names it"
        );
        assert!(
            !label.passes_filter("minecraft:dirt"),
            "a whitelist refuses the rest"
        );
    }

    // --- the regulating budget (ItemFilter.calculateMaxTransferAmount) ---

    #[test]
    fn regulating_fills_the_destination_to_the_entry_and_no_further() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.entries[0] = entry("minecraft:cobblestone", 10);
        let target = [slot("minecraft:cobblestone", 8)];
        assert_eq!(
            label.budget("minecraft:cobblestone", &target),
            2,
            "two short of ten"
        );
        let full = [slot("minecraft:cobblestone", 10)];
        assert_eq!(
            label.budget("minecraft:cobblestone", &full),
            0,
            "full: nothing to do"
        );
        let overflowing = [slot("minecraft:cobblestone", 40)];
        assert_eq!(label.budget("minecraft:cobblestone", &overflowing), 0);
    }

    #[test]
    fn a_regulating_entry_counts_only_the_stacks_it_names() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.entries[0] = named_entry("minecraft:cobblestone", 2, "named");
        // The destination holds one named and eight plain: only the named one is
        // the stack the entry names.
        let target = [
            named_slot("minecraft:cobblestone", 1, "named"),
            slot("minecraft:cobblestone", 8),
        ];
        assert_eq!(
            label.budget_stack("minecraft:cobblestone", Some("named"), &target),
            1,
            "one short of two, not nine past it"
        );
    }

    #[test]
    fn a_regulating_entry_without_components_counts_every_patch_of_its_item() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.entries[0] = entry("minecraft:cobblestone", 10);
        let target = [
            named_slot("minecraft:cobblestone", 4, "named"),
            slot("minecraft:cobblestone", 3),
        ];
        assert_eq!(
            label.budget("minecraft:cobblestone", &target),
            3,
            "a tokenless entry keeps upstream's item count"
        );
    }

    #[test]
    fn regulating_never_moves_more_than_four_at_once() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.entries[0] = entry("minecraft:cobblestone", 64);
        assert_eq!(
            label.budget("minecraft:cobblestone", &[]),
            4,
            "the regulating cap, not the amount upgrades"
        );
        label.amount_upgrades = 63;
        assert_eq!(
            label.budget("minecraft:cobblestone", &[]),
            4,
            "the cap wins over 64"
        );
    }

    #[test]
    fn regulating_leaves_an_unfiltered_item_to_the_amount_rule() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.entries[0] = entry("minecraft:cobblestone", 10);
        label.amount_upgrades = 3;
        assert_eq!(
            label.budget("minecraft:dirt", &[]),
            4,
            "no entry for dirt: 1 + 3, as upstream leaves maxAmount at the default"
        );
    }

    // --- the exact-count budget (ItemFilter.calculateMaxTransferAmount, exact_count) ---

    #[test]
    fn an_exact_count_entry_moves_exactly_its_number_gathered_across_slots() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = entry("minecraft:stone", 32);
        let source = [slot("minecraft:stone", 20), slot("minecraft:stone", 12)];
        let plan = label.plan(&source, &[]).expect("32 across two slots");
        assert_eq!(plan.item, "minecraft:stone");
        assert_eq!(plan.amount, 32, "the exact number, not one");
    }

    #[test]
    fn an_exact_count_entry_the_source_cannot_supply_moves_nothing() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = entry("minecraft:stone", 40);
        let source = [slot("minecraft:stone", 20), slot("minecraft:stone", 12)];
        assert!(label.plan(&source, &[]).is_none(), "32 is not 40");
    }

    #[test]
    fn an_exact_count_gather_counts_only_the_item_the_entry_names() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = entry("minecraft:stone", 40);
        let source = [slot("minecraft:stone", 20), slot("minecraft:dirt", 30)];
        assert!(label.plan(&source, &[]).is_none(), "dirt is not stone");
    }

    #[test]
    fn an_exact_count_above_the_amount_rule_budget_moves_nothing() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:stone", 32);
        let source = [slot("minecraft:stone", 64)];
        assert!(
            label.plan(&source, &[]).is_none(),
            "exact 32 is above the default maximum of 1"
        );
    }

    #[test]
    fn an_exact_count_kind_leaves_an_unlisted_item_to_the_amount_rule() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.amount_upgrades = 3;
        label.entries[0] = entry("minecraft:stone", 32);
        let plan = label
            .plan(&[slot("minecraft:dirt", 5)], &[])
            .expect("a blacklist lets dirt through");
        assert_eq!(
            plan.amount, 4,
            "no entry: 1 + 3, as upstream leaves maxAmount at the default"
        );
    }

    #[test]
    fn an_exact_count_move_is_all_or_nothing() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        assert!(label.move_is_complete(32, 32));
        assert!(!label.move_is_complete(32, 20), "a short insert aborts");
        let ordinary = config();
        assert!(ordinary.move_is_complete(1, 1), "others keep what they got");
        assert!(
            ordinary.move_is_complete(4, 2),
            "a partial ordinary move is fine"
        );
    }

    #[test]
    fn an_exact_label_offers_every_slot_the_source_can_supply() {
        // ItemFilter.transferItems goes on to the next source slot when the
        // destination refuses the exact insert, so each satisfiable slot is a
        // candidate: the one that failed first must not end the activation.
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = entry("minecraft:stone", 32);
        label.entries[1] = entry("minecraft:dirt", 16);
        let source = [slot("minecraft:stone", 32), slot("minecraft:dirt", 16)];
        let plans: Vec<(String, u32)> = label
            .plans_where(&source, &[], &|_, _| false)
            .into_iter()
            .map(|plan| (plan.item, plan.amount))
            .collect();
        assert_eq!(
            plans,
            vec![
                ("minecraft:stone".to_owned(), 32),
                ("minecraft:dirt".to_owned(), 16)
            ],
            "every satisfiable slot, in source order"
        );
        assert_eq!(
            label.plan_where(&source, &[], &|_, _| false),
            label
                .plans_where(&source, &[], &|_, _| false)
                .into_iter()
                .next(),
            "the plan is the first candidate"
        );
    }

    #[test]
    fn an_exact_label_offers_no_slot_the_source_cannot_supply() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = entry("minecraft:stone", 32);
        label.entries[1] = entry("minecraft:dirt", 16);
        let source = [slot("minecraft:stone", 20), slot("minecraft:dirt", 16)];
        let plans = label.plans_where(&source, &[], &|_, _| false);
        assert_eq!(plans.len(), 1, "only the dirt can supply its number");
        assert_eq!(plans[0].item, "minecraft:dirt");
        assert_eq!(plans[0].amount, 16);
    }

    #[test]
    fn a_plain_label_offers_one_operation() {
        // Upstream breaks after the first transfer for every non-exact kind, so
        // a second slot is never a second operation.
        let mut label = config();
        label.amount_upgrades = 3;
        let source = [slot("minecraft:stone", 10), slot("minecraft:dirt", 10)];
        let plans = label.plans_where(&source, &[], &|_, _| false);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].item, "minecraft:stone");
        assert_eq!(plans[0].amount, 4, "1 + 3, the amount rule");
    }

    #[test]
    fn the_exact_count_kind_is_named_and_the_command_sets_it() {
        assert_eq!(FilterKind::ExactCount.name(), "exact_count");
        assert_eq!(
            Command::parse(&words("transfer_labels type 10 64 -3 up exact_count")),
            Ok(Command::Kind {
                key: LabelKey {
                    pos: [10, 64, -3],
                    face: Face::Up
                },
                kind: FilterKind::ExactCount
            })
        );
    }

    #[test]
    fn an_exact_count_kind_button_click_returns_to_the_cycle() {
        let mut label = menu_label();
        label.kind = FilterKind::ExactCount;
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.kind, FilterKind::Normal);
    }

    // --- which item moves (ItemFilter.transferItems) ---

    #[test]
    fn the_first_source_slot_that_passes_the_filter_is_the_one_moved() {
        let label = config();
        let source = [slot("minecraft:dirt", 5), slot("minecraft:cobblestone", 3)];
        let plan = label.plan(&source, &[]).expect("something to move");
        assert_eq!(plan.item, "minecraft:dirt", "slot 0 is first");
        assert_eq!(plan.amount, 1);
    }

    #[test]
    fn a_filtered_out_slot_is_skipped_for_a_later_one() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:cobblestone", 1);
        let source = [slot("minecraft:dirt", 5), slot("minecraft:cobblestone", 3)];
        let plan = label.plan(&source, &[]).expect("cobblestone passes");
        assert_eq!(plan.item, "minecraft:cobblestone");
    }

    #[test]
    fn nothing_plans_when_no_slot_passes_or_the_source_is_empty() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:cobblestone", 1);
        assert!(label.plan(&[slot("minecraft:dirt", 5)], &[]).is_none());
        assert!(label.plan(&[], &[]).is_none());
    }

    #[test]
    fn a_slot_the_label_cannot_take_from_is_skipped() {
        let label = config();
        let source = [
            Slot {
                item: "minecraft:dirt".to_owned(),
                count: 5,
                can_take: false,
                components: None,
            },
            slot("minecraft:cobblestone", 2),
        ];
        let plan = label
            .plan(&source, &[])
            .expect("the second slot can be taken from");
        assert_eq!(plan.item, "minecraft:cobblestone");
    }

    #[test]
    fn a_regulating_plan_moves_nothing_once_the_destination_is_full() {
        let mut label = config();
        label.kind = FilterKind::Regulating;
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:cobblestone", 10);
        let source = [slot("minecraft:cobblestone", 64)];
        let target = [slot("minecraft:cobblestone", 10)];
        assert!(
            label.plan(&source, &target).is_none(),
            "nothing left to move"
        );
        let short = [slot("minecraft:cobblestone", 7)];
        let plan = label.plan(&source, &short).expect("three short of ten");
        assert_eq!(plan.amount, 3);
    }

    // --- the block a label joins (ItemFilter.work) ---

    #[test]
    fn a_face_names_its_neighbour_and_its_opposite() {
        assert_eq!(Face::Up.offset(), [0, 1, 0]);
        assert_eq!(Face::Up.opposite(), Face::Down);
        assert_eq!(Face::North.offset(), [0, 0, -1]);
        assert_eq!(Face::East.opposite(), Face::West);
        for face in Face::ALL {
            assert_eq!(face.opposite().opposite(), face);
            let [x, y, z] = face.offset();
            assert_eq!(face.opposite().offset(), [-x, -y, -z]);
        }
    }

    #[test]
    fn a_label_between_two_blocks_is_the_labelled_one_and_the_neighbour() {
        let key = LabelKey {
            pos: [10, 64, -3],
            face: Face::Up,
        };
        assert_eq!(key.target(), [10, 65, -3]);
        assert_eq!(key.from_face(), Face::Up);
        assert_eq!(key.to_face(), Face::Down);
    }

    // --- what is saved (the level attachment's codec) ---

    #[test]
    fn a_label_config_survives_its_text_form() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.kind = FilterKind::Regulating;
        label.amount_upgrades = 7;
        label.speed_upgrades = 4;
        label.entries[0] = entry("minecraft:cobblestone", 12);
        label.entries[19] = entry("minecraft:dirt", 3);
        let text = label.encode();
        let back = LabelConfig::decode(&text).expect("its own text decodes");
        assert_eq!(back, label);
    }

    #[test]
    fn garbage_is_refused_rather_than_guessed() {
        assert!(LabelConfig::decode("mode=sideways").is_none());
        assert!(LabelConfig::decode("kind=nonsense").is_none());
        assert!(LabelConfig::decode("amount=seven").is_none());
        assert!(LabelConfig::decode("slot99=minecraft:dirt,1").is_none());
        assert!(
            LabelConfig::decode("").is_none(),
            "an empty text is no label"
        );
    }

    #[test]
    fn the_store_keeps_labels_by_position_and_face() {
        let mut store = LabelStore::default();
        let top = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let side = LabelKey {
            pos: [1, 2, 3],
            face: Face::North,
        };
        assert!(store.is_empty());
        store.insert(top, config());
        store.insert(side, config());
        assert_eq!(store.len(), 2, "two faces of one block are two labels");
        assert!(store.get(&top).is_some());
        assert_eq!(store.remove(&top).map(|_| ()), Some(()));
        assert!(store.get(&top).is_none());
        assert_eq!(store.len(), 1);
        assert!(
            store.remove(&top).is_none(),
            "removing twice is not an error"
        );
    }

    #[test]
    fn a_broken_block_takes_every_label_on_it_and_no_neighbour() {
        let mut store = LabelStore::default();
        let top = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let side = LabelKey {
            pos: [1, 2, 3],
            face: Face::Down,
        };
        let beside = LabelKey {
            pos: [1, 2, 4],
            face: Face::Up,
        };
        store.insert(top, config());
        store.insert(side, LabelConfig::of(LabelFlow::Insert));
        store.insert(beside, config());
        assert_eq!(
            store.remove_at_where([1, 2, 3], |_key, _label| false),
            2,
            "both faces of the block"
        );
        assert!(
            store.get(&top).is_none(),
            "the up label went with the block"
        );
        assert!(
            store.get(&side).is_none(),
            "the down label went with it too"
        );
        assert!(
            store.get(&beside).is_some(),
            "the neighbour keeps its label"
        );
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn a_label_its_block_still_answers_stays() {
        let mut store = LabelStore::default();
        let kept = LabelKey {
            pos: [1, 2, 3],
            face: Face::Up,
        };
        let dead = LabelKey {
            pos: [1, 2, 3],
            face: Face::Down,
        };
        store.insert(kept, config());
        store.insert(dead, LabelConfig::of(LabelFlow::Insert));
        assert_eq!(
            store.remove_at_where([1, 2, 3], |_key, label| label.flow.is_extract()),
            1,
            "only the label the block no longer answers"
        );
        assert!(store.get(&kept).is_some());
        assert!(store.get(&dead).is_none());
    }

    #[test]
    fn a_position_with_no_label_removes_nothing() {
        let mut store = LabelStore::default();
        store.insert(
            LabelKey {
                pos: [0, 0, 0],
                face: Face::Up,
            },
            config(),
        );
        assert_eq!(store.remove_at_where([5, 5, 5], |_key, _label| false), 0);
        assert_eq!(store.len(), 1, "the label elsewhere stays");
    }

    #[test]
    fn a_store_survives_the_saved_records() {
        let mut store = LabelStore::default();
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[3] = entry("minecraft:cobblestone", 5);
        store.insert(
            LabelKey {
                pos: [-4, 70, 12],
                face: Face::West,
            },
            label,
        );
        store.insert(
            LabelKey {
                pos: [0, 0, 0],
                face: Face::Down,
            },
            config(),
        );
        let records = store.encode();
        assert_eq!(records.len(), 2);
        let back = LabelStore::decode(&records);
        assert_eq!(back, store);
        assert_eq!(
            back.keys().collect::<Vec<_>>(),
            vec![
                &LabelKey {
                    pos: [-4, 70, 12],
                    face: Face::West
                },
                &LabelKey {
                    pos: [0, 0, 0],
                    face: Face::Down
                },
            ],
            "the saved order is the key order, so a rebuild writes the same bytes"
        );
    }

    #[test]
    fn a_broken_saved_record_is_dropped_not_fatal() {
        let records = vec![
            (
                "1,2,3,up".to_owned(),
                "mode=blacklist\nkind=normal".to_owned(),
            ),
            (
                "not-a-key".to_owned(),
                "mode=blacklist\nkind=normal".to_owned(),
            ),
            ("4,5,6,up".to_owned(), "mode=sideways".to_owned()),
        ];
        let store = LabelStore::decode(&records);
        assert_eq!(store.len(), 1, "only the sound record survives");
    }

    // --- the command grammar ---

    fn words(line: &str) -> Vec<&str> {
        line.split_whitespace().collect()
    }

    #[test]
    fn the_command_addresses_a_label_by_position_and_face() {
        let key = LabelKey {
            pos: [10, 64, -3],
            face: Face::Up,
        };
        assert_eq!(
            Command::parse(&words("transfer_labels amount 10 64 -3 up 5")),
            Ok(Command::Amount { key, amount: 5 })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels filter 10 64 -3 up whitelist")),
            Ok(Command::Filter {
                key,
                mode: FilterMode::Whitelist
            })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels type 10 64 -3 up regulating")),
            Ok(Command::Kind {
                key,
                kind: FilterKind::Regulating
            })
        );
        assert_eq!(
            Command::parse(&words(
                "transfer_labels entry 10 64 -3 up 0 minecraft:cobblestone 12"
            )),
            Ok(Command::Entry {
                key,
                slot: 0,
                item: "minecraft:cobblestone".to_owned(),
                count: 12
            })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels clear 10 64 -3 up 0")),
            Ok(Command::Clear { key, slot: 0 })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels speed 10 64 -3 up 38")),
            Ok(Command::Speed { key, speed: 38 })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels remove 10 64 -3 up")),
            Ok(Command::Remove { key })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels info 10 64 -3 up")),
            Ok(Command::Info { key })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels list")),
            Ok(Command::List { page: 0 })
        );
        assert_eq!(
            Command::parse(&words("transfer_labels list 3")),
            Ok(Command::List { page: 2 }),
            "the command's pages are 1-based"
        );
        assert!(Command::parse(&words("transfer_labels list 0")).is_err());
        assert!(Command::parse(&words("transfer_labels list many")).is_err());
    }

    #[test]
    fn a_malformed_command_is_refused_with_a_reason() {
        assert!(Command::parse(&words("transfer_labels")).is_err());
        assert!(Command::parse(&words("transfer_labels info 10 64 up")).is_err());
        assert!(Command::parse(&words("transfer_labels info 10 64 -3 sideways")).is_err());
        assert!(Command::parse(&words("transfer_labels amount 10 64 -3 up")).is_err());
        assert!(
            Command::parse(&words(
                "transfer_labels entry 10 64 -3 up 20 minecraft:dirt 1"
            ))
            .is_err()
        );
        assert!(Command::parse(&words("transfer_labels entry 10 64 -3 up 0 not an item")).is_err());
        assert!(Command::parse(&words("transfer_labels type 10 64 -3 up nonsense")).is_err());
        assert!(Command::parse(&words("somethingelse list")).is_err());
    }

    // --- what coming off a label hands back (review 2026-11-18) ---

    #[test]
    fn only_upgrades_that_were_paid_for_come_back_with_the_label() {
        // The harness command sets amount/speed without consuming anything, so those
        // upgrades were never paid for: taking the label off must return the one label
        // item and nothing else.
        let mut label = config();
        label.set_amount(63);
        label.set_speed(38);
        assert_eq!(label.refund_items(), 1);
    }

    #[test]
    fn a_paid_upgrade_is_refunded_with_the_label() {
        let mut label = config();
        label.pay_amount(3);
        label.pay_speed(2);
        assert_eq!(label.refund_items(), 6, "the label plus five upgrades");
    }

    #[test]
    fn a_command_that_lowers_the_count_below_what_was_paid_refunds_only_what_stays() {
        let mut label = config();
        label.pay_amount(5);
        label.set_amount(2);
        assert_eq!(
            label.paid_amount, 2,
            "the paid count follows the label down"
        );
        assert_eq!(label.refund_items(), 3);
    }

    #[test]
    fn an_old_text_without_paid_counters_keeps_its_upgrades_refundable() {
        // 0.2.0 wrote only `amount=`/`speed=`; those upgrades were paid for by the
        // player before the command could set them, so an old save stays refundable.
        let label = LabelConfig::decode("mode=blacklist\nkind=normal\namount=4\nspeed=1\n")
            .expect("a 0.2.0 label text");
        assert_eq!(label.amount_upgrades, 4);
        assert_eq!(label.paid_amount, 4);
        assert_eq!(label.paid_speed, 1);
        assert_eq!(label.refund_items(), 6);
    }

    #[test]
    fn an_eye_reaches_the_labelled_block_it_touches_but_not_one_across_the_room() {
        let eye = [0.5, 65.62, 0.5];
        assert!(within_reach(eye, [0, 64, 0], 4.5));
        assert!(within_reach(eye, [4, 64, 0], 4.5));
        assert!(!within_reach(eye, [5, 64, 0], 4.5));
    }

    #[test]
    fn the_list_is_paged_so_a_large_level_never_floods_the_chat() {
        assert_eq!(LIST_PAGE_SIZE, 16);
        assert_eq!(list_page(0, 0), (0, 0));
        assert_eq!(list_page(10, 0), (0, 10));
        assert_eq!(list_page(100, 0), (0, 16));
        assert_eq!(list_page(100, 1), (16, 32));
        assert_eq!(list_page(100, 6), (96, 100));
        assert_eq!(list_page(100, 7), (100, 100));
        assert_eq!(list_page(100, 9_000), (100, 100), "past the end is empty");
    }

    #[test]
    fn the_command_lists_one_page_at_a_time() {
        let parse = |line: &str| Command::parse(&line.split_whitespace().collect::<Vec<_>>());
        assert_eq!(
            parse("transfer_labels list 2"),
            Ok(Command::List { page: 1 })
        );
        assert_eq!(
            parse("transfer_labels list"),
            Ok(Command::List { page: 0 }),
            "no number is the first page"
        );
        assert!(parse("transfer_labels list 0").is_err());
        assert!(parse("transfer_labels list 2 3").is_err());
    }

    #[test]
    fn the_entry_count_defaults_to_one() {
        assert_eq!(
            Command::parse(&words("transfer_labels entry 10 64 -3 up 3 minecraft:dirt")),
            Ok(Command::Entry {
                key: LabelKey {
                    pos: [10, 64, -3],
                    face: Face::Up
                },
                slot: 3,
                item: "minecraft:dirt".to_owned(),
                count: 1
            })
        );
    }

    // --- the insert label (slice 2, 2026-11-21) ---

    #[test]
    fn the_two_label_items_name_the_two_flows() {
        assert_eq!(
            LabelFlow::of_item(EXTRACT_LABEL_ITEM),
            Some(LabelFlow::Extract)
        );
        assert_eq!(
            LabelFlow::of_item(INSERT_LABEL_ITEM),
            Some(LabelFlow::Insert)
        );
        assert_eq!(
            LabelFlow::of_item("minecraft:chest"),
            None,
            "a chest is not a label item"
        );
        for flow in [LabelFlow::Extract, LabelFlow::Insert] {
            assert_eq!(
                LabelFlow::of_item(flow.item_id()),
                Some(flow),
                "{} names its own item",
                flow.name()
            );
            assert_eq!(LabelFlow::parse(flow.name()), Some(flow), "{}", flow.name());
        }
        assert_eq!(LabelFlow::parse("sideways"), None);
    }

    #[test]
    fn a_fresh_label_of_either_item_extracts_until_it_is_told_otherwise() {
        assert_eq!(LabelConfig::default().flow, LabelFlow::Extract);
        assert_eq!(LabelConfig::of(LabelFlow::Insert).flow, LabelFlow::Insert);
        assert_eq!(
            LabelConfig::of(LabelFlow::Insert).interval_ticks(),
            20,
            "the insert label moves at the same rate"
        );
        assert_eq!(
            LabelConfig::of(LabelFlow::Insert).transfer_amount(),
            1,
            "and the same amount"
        );
    }

    #[test]
    fn an_insert_label_takes_from_the_neighbour_and_gives_to_the_labelled_block() {
        let key = LabelKey {
            pos: [10, 64, -3],
            face: Face::Up,
        };
        let (source, sink) = key.endpoints(LabelFlow::Extract);
        assert_eq!(
            source,
            Endpoint {
                pos: [10, 64, -3],
                face: Face::Up
            },
            "an extract label pulls from the block it is stuck to"
        );
        assert_eq!(
            sink,
            Endpoint {
                pos: [10, 65, -3],
                face: Face::Down
            },
            "and pushes into the block across the face"
        );
        let (source, sink) = key.endpoints(LabelFlow::Insert);
        assert_eq!(
            source,
            Endpoint {
                pos: [10, 65, -3],
                face: Face::Down
            },
            "an insert label pulls from the block across the face"
        );
        assert_eq!(
            sink,
            Endpoint {
                pos: [10, 64, -3],
                face: Face::Up
            },
            "and pushes into the block it is stuck to"
        );
    }

    #[test]
    fn a_label_saves_its_flow_and_an_old_text_reads_as_extract() {
        let mut label = LabelConfig::of(LabelFlow::Insert);
        label.amount_upgrades = 2;
        let back = LabelConfig::decode(&label.encode()).expect("its own text decodes");
        assert_eq!(back.flow, LabelFlow::Insert);
        assert_eq!(back.amount_upgrades, 2, "the rest still round-trips");
        let old = LabelConfig::decode("mode=blacklist\nkind=normal\namount=4\nspeed=1\n")
            .expect("a 0.2.1 text");
        assert_eq!(
            old.flow,
            LabelFlow::Extract,
            "a label saved before the insert label existed is an extract label"
        );
    }

    #[test]
    fn a_removal_hands_back_the_item_that_was_attached() {
        assert_eq!(
            LabelConfig::of(LabelFlow::Extract).refund_item(),
            EXTRACT_LABEL_ITEM
        );
        assert_eq!(
            LabelConfig::of(LabelFlow::Insert).refund_item(),
            INSERT_LABEL_ITEM
        );
    }

    // --- the fluid labels (slice 3, 2026-12-16) ---

    #[test]
    fn the_four_label_items_name_the_four_flows() {
        for flow in [
            LabelFlow::Extract,
            LabelFlow::Insert,
            LabelFlow::FluidExtract,
            LabelFlow::FluidInsert,
        ] {
            assert_eq!(
                LabelFlow::of_item(flow.item_id()),
                Some(flow),
                "{} names its own item",
                flow.name()
            );
            assert_eq!(LabelFlow::parse(flow.name()), Some(flow), "{}", flow.name());
        }
        assert_eq!(
            LabelFlow::of_item("minecraft:bucket"),
            None,
            "a bucket is not a label"
        );
        assert!(
            LabelFlow::FluidExtract.is_fluid(),
            "the fluid extract label"
        );
        assert!(LabelFlow::FluidInsert.is_fluid(), "the fluid insert label");
        assert!(
            !LabelFlow::Extract.is_fluid(),
            "the item labels are not fluid"
        );
        assert!(!LabelFlow::Insert.is_fluid());
    }

    #[test]
    fn a_fluid_extract_label_pulls_from_the_labelled_block_and_an_insert_fills_it() {
        let key = LabelKey {
            pos: [10, 64, -3],
            face: Face::Up,
        };
        let (source, sink) = key.endpoints(LabelFlow::FluidExtract);
        assert_eq!(
            source,
            Endpoint {
                pos: [10, 64, -3],
                face: Face::Up
            },
            "a fluid extract label pulls from the block it is stuck to"
        );
        assert_eq!(
            sink,
            Endpoint {
                pos: [10, 65, -3],
                face: Face::Down
            }
        );
        let (source, sink) = key.endpoints(LabelFlow::FluidInsert);
        assert_eq!(
            source,
            Endpoint {
                pos: [10, 65, -3],
                face: Face::Down
            },
            "a fluid insert label pulls from the block across the face"
        );
        assert_eq!(
            sink,
            Endpoint {
                pos: [10, 64, -3],
                face: Face::Up
            }
        );
    }

    #[test]
    fn a_fluid_label_moves_whole_buckets_per_amount_unit() {
        let mut label = LabelConfig::of(LabelFlow::FluidExtract);
        assert_eq!(
            label.default_budget(),
            100,
            "one unit of 100 mB with no upgrade"
        );
        label.amount_upgrades = 9;
        assert_eq!(label.default_budget(), 1000, "ten units: a whole bucket");
        let item = LabelConfig::of(LabelFlow::Extract);
        assert_eq!(
            item.default_budget(),
            1,
            "an item label still moves one item"
        );
    }

    #[test]
    fn a_regulating_fluid_entry_is_not_capped_at_four() {
        let mut label = LabelConfig::of(LabelFlow::FluidExtract);
        label.kind = FilterKind::Regulating;
        label.amount_upgrades = 9;
        label.entries[0] = entry("minecraft:water", 600);
        let target = [slot("minecraft:water", 100)];
        assert_eq!(
            label.budget("minecraft:water", &target),
            500,
            "min(needed 500, default maximum 1000)"
        );
        assert!(
            label.budget("minecraft:water", &target) > REGULATING_CAP,
            "the item filter's four-cap does not apply to fluids"
        );
        let mut item = LabelConfig::of(LabelFlow::Extract);
        item.kind = FilterKind::Regulating;
        item.entries[0] = entry("minecraft:cobblestone", 10);
        assert_eq!(
            item.budget("minecraft:cobblestone", &[]),
            4,
            "items keep the cap"
        );
    }

    #[test]
    fn a_fluid_label_saves_its_flow() {
        let label = LabelConfig::of(LabelFlow::FluidInsert);
        let back = LabelConfig::decode(&label.encode()).expect("its own text decodes");
        assert_eq!(back.flow, LabelFlow::FluidInsert);
        let old = LabelConfig::decode("mode=blacklist\nkind=normal\namount=4\nspeed=1\n")
            .expect("a 0.2.1 text");
        assert_eq!(
            old.flow,
            LabelFlow::Extract,
            "an old text is an item extract label"
        );
    }

    #[test]
    fn a_fluid_label_keeps_the_rate_rules() {
        let mut label = LabelConfig::of(LabelFlow::FluidInsert);
        assert_eq!(label.interval_ticks(), 20);
        label.speed_upgrades = 38;
        assert_eq!(label.interval_ticks(), 1);
        assert!(label.is_due(20));
    }

    // --- the label menu (upstream's Titanium addon container) ---

    fn menu_label() -> LabelConfig {
        LabelConfig::of(LabelFlow::Extract)
    }

    fn held(item: &str, count: u32) -> Option<Stack> {
        Some(Stack {
            item: item.to_owned(),
            count,
            components: None,
        })
    }

    #[test]
    fn the_accessor_is_not_a_label_item() {
        assert!(is_label_item(EXTRACT_LABEL_ITEM));
        assert!(is_label_item(FLUID_INSERT_LABEL_ITEM));
        assert!(
            !is_label_item(ACCESSOR_ITEM),
            "the accessor opens a menu, it is not a label"
        );
        assert_eq!(LabelFlow::of_item(ACCESSOR_ITEM), None);
    }

    #[test]
    fn the_label_menu_puts_every_widget_where_the_layout_says() {
        assert_eq!(menu_target(0), MenuTarget::Filter(0));
        assert_eq!(menu_target(19), MenuTarget::Filter(19));
        assert_eq!(menu_target(20), MenuTarget::Whitelist);
        assert_eq!(menu_target(21), MenuTarget::Kind);
        assert_eq!(menu_target(22), MenuTarget::Amount);
        assert_eq!(menu_target(23), MenuTarget::Speed);
        assert_eq!(menu_target(24), MenuTarget::Other);
        assert_eq!(menu_target(53), MenuTarget::Other);
        assert_eq!(menu_target(54), MenuTarget::Inventory(0));
        assert_eq!(menu_target(89), MenuTarget::Inventory(35));
        assert_eq!(menu_target(90), MenuTarget::Other);
        assert_eq!(menu_target(-999), MenuTarget::Outside);
    }

    #[test]
    fn a_filter_slot_takes_a_stack_and_gives_it_back() {
        let mut label = menu_label();
        let placed = click_menu(
            &mut label,
            MenuTarget::Filter(3),
            0,
            PICKUP,
            held("minecraft:dirt", 10),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(placed.cursor, None, "the whole stack went in");
        assert_eq!(placed.slot, Some(held("minecraft:dirt", 10)));
        assert_eq!(label.entries[3], entry("minecraft:dirt", 10));
        let taken = click_menu(
            &mut label,
            MenuTarget::Filter(3),
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(taken.cursor, held("minecraft:dirt", 10));
        assert_eq!(taken.slot, Some(None), "the take wrote the slot empty");
        assert_eq!(label.entries[3], None);
    }

    #[test]
    fn a_filter_slot_merges_up_to_the_stack_limit_and_swaps_the_rest() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:dirt", 60);
        let merged = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            held("minecraft:dirt", 10),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(merged.slot, Some(held("minecraft:dirt", 64)));
        assert_eq!(merged.cursor, held("minecraft:dirt", 6), "six did not fit");
        let swapped = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            held("minecraft:cobblestone", 3),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(swapped.slot, Some(held("minecraft:cobblestone", 3)));
        assert_eq!(swapped.cursor, held("minecraft:dirt", 64));
    }

    #[test]
    fn a_bucket_in_a_fluid_filters_grid_names_the_fluid_it_holds() {
        let mut slot = None;
        click_fluid_filter(
            &mut slot,
            held("minecraft:lava_bucket", 1).as_ref(),
            Some(("minecraft:lava".to_owned(), 1000)),
            None,
        );
        assert_eq!(slot, entry("minecraft:lava", 1000));
    }

    #[test]
    fn a_stack_that_holds_no_fluid_clears_the_entry() {
        let mut slot = entry("minecraft:water", 1000);
        click_fluid_filter(&mut slot, held("minecraft:dirt", 16).as_ref(), None, None);
        assert_eq!(slot, None);
    }

    #[test]
    fn an_empty_cursor_clears_the_fluid_entry() {
        let mut slot = entry("minecraft:lava", 1000);
        click_fluid_filter(&mut slot, None, None, None);
        assert_eq!(slot, None);
    }

    #[test]
    fn a_second_bucket_replaces_the_fluid_entry() {
        let mut slot = entry("minecraft:water", 1000);
        click_fluid_filter(
            &mut slot,
            held("minecraft:lava_bucket", 1).as_ref(),
            Some(("minecraft:lava".to_owned(), 1000)),
            None,
        );
        assert_eq!(slot, entry("minecraft:lava", 1000));
    }

    #[test]
    fn a_shifted_bucket_names_its_fluid_in_the_first_empty_slot() {
        let mut entries: Vec<Option<FilterEntry>> = vec![None; FILTER_SLOTS];
        let at =
            name_fluid_into_filter(&mut entries, "minecraft:lava", 1000, Some("minecraft:lava"));
        assert_eq!(at, Some(0));
        assert_eq!(
            entries[0],
            tagged_entry("minecraft:lava", 1000, "minecraft:lava")
        );
        assert!(
            entries[1..].iter().all(Option::is_none),
            "one bucket names one slot"
        );
    }

    #[test]
    fn a_shifted_bucket_rewrites_the_entry_that_names_its_fluid() {
        let mut entries: Vec<Option<FilterEntry>> = vec![None; FILTER_SLOTS];
        entries[3] = entry("minecraft:lava", 500);
        let at = name_fluid_into_filter(&mut entries, "minecraft:lava", 1000, None);
        assert_eq!(at, Some(3), "the fluid's own entry, not a new slot");
        assert_eq!(
            entries[3],
            entry("minecraft:lava", 1000),
            "the click's amount replaces the old one, it is not added"
        );
    }

    #[test]
    fn a_shifted_bucket_takes_the_first_empty_slot_and_leaves_another_fluid() {
        let mut entries: Vec<Option<FilterEntry>> = vec![None; FILTER_SLOTS];
        entries[0] = entry("minecraft:water", 1000);
        let at = name_fluid_into_filter(&mut entries, "minecraft:lava", 1000, None);
        assert_eq!(at, Some(1));
        assert_eq!(
            entries[0],
            entry("minecraft:water", 1000),
            "another fluid's entry is not touched"
        );
    }

    #[test]
    fn a_shifted_bucket_skips_a_grid_full_of_other_fluids() {
        let mut entries: Vec<Option<FilterEntry>> =
            vec![entry("minecraft:water", 1000); FILTER_SLOTS];
        let before = entries.clone();
        let at =
            name_fluid_into_filter(&mut entries, "minecraft:lava", 1000, Some("minecraft:lava"));
        assert_eq!(at, None);
        assert_eq!(entries, before);
    }

    #[test]
    fn an_item_entry_draws_its_item_and_count() {
        let slot = entry("minecraft:dirt", 16).unwrap();
        assert_eq!(
            slot.display(LabelFlow::Extract, None),
            Some(("minecraft:dirt", 16)),
            "an item entry draws its own item and count"
        );
    }

    #[test]
    fn an_item_entry_ignores_a_bucket_answer() {
        let slot = entry("minecraft:dirt", 16).unwrap();
        assert_eq!(
            slot.display(LabelFlow::Insert, Some("minecraft:water_bucket")),
            Some(("minecraft:dirt", 16)),
            "an item id is drawn even when the game names a fluid's bucket"
        );
    }

    #[test]
    fn a_fluid_entry_draws_its_bucket_as_one_item() {
        let slot = entry("minecraft:water", 1000).unwrap();
        assert_eq!(
            slot.display(LabelFlow::FluidExtract, Some("minecraft:water_bucket")),
            Some(("minecraft:water_bucket", 1)),
            "the bucket, one of it - never the 1,000 mB as a stack count"
        );
    }

    #[test]
    fn a_fluid_entry_without_a_bucket_draws_nothing() {
        let slot = entry("c:molten_iron", 1000).unwrap();
        assert_eq!(
            slot.display(LabelFlow::FluidInsert, None),
            None,
            "a fluid the game has no bucket for has nothing to draw"
        );
    }

    #[test]
    fn a_right_click_moves_one_and_takes_half() {
        let mut label = menu_label();
        let one = click_menu(
            &mut label,
            MenuTarget::Filter(1),
            1,
            PICKUP,
            held("minecraft:dirt", 5),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(one.slot, Some(held("minecraft:dirt", 1)));
        assert_eq!(one.cursor, held("minecraft:dirt", 4));
        label.entries[1] = entry("minecraft:dirt", 5);
        let half = click_menu(
            &mut label,
            MenuTarget::Filter(1),
            1,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            half.cursor,
            held("minecraft:dirt", 3),
            "five splits three and two"
        );
        assert_eq!(half.slot, Some(held("minecraft:dirt", 2)));
        let merge = click_menu(
            &mut label,
            MenuTarget::Filter(1),
            1,
            PICKUP,
            held("minecraft:dirt", 1),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            merge.slot,
            Some(held("minecraft:dirt", 3)),
            "one more onto two"
        );
        assert_eq!(merge.cursor, None);
    }

    #[test]
    fn a_filter_slot_takes_a_stack_and_keeps_its_components() {
        let taken = filter_slot_insert(None, "minecraft:stone", Some("PATCH"), 4, 64);
        let (entry, went) = taken.expect("an empty slot takes a stack");
        assert_eq!(went, 4);
        assert_eq!(entry.item, "minecraft:stone");
        assert_eq!(entry.count, 4);
        assert_eq!(entry.components.as_deref(), Some("PATCH"));
        assert_eq!(entry.tag, None);
        assert_eq!(
            filter_slot_insert(None, "minecraft:stone", None, 0, 64),
            None
        );
    }

    #[test]
    fn a_filter_slot_merges_the_same_item_up_to_its_limit() {
        let held = FilterEntry {
            item: "minecraft:stone".to_owned(),
            count: 60,
            components: None,
            tag: None,
        };
        let merged = filter_slot_insert(Some(&held), "minecraft:stone", None, 8, 64);
        let (entry, went) = merged.expect("the same item merges");
        assert_eq!((entry.count, went), (64, 4), "four fit of eight");
        let full = FilterEntry {
            count: 64,
            ..held.clone()
        };
        let full_insert = filter_slot_insert(Some(&full), "minecraft:stone", None, 8, 64);
        assert_eq!(full_insert, None, "a full slot takes nothing");
    }

    #[test]
    fn a_filter_slot_refuses_another_item_or_another_component_patch() {
        let held = FilterEntry {
            item: "minecraft:stone".to_owned(),
            count: 1,
            components: Some("PATCH".to_owned()),
            tag: None,
        };
        assert_eq!(
            filter_slot_insert(Some(&held), "minecraft:dirt", None, 4, 64),
            None
        );
        let other = filter_slot_insert(Some(&held), "minecraft:stone", Some("OTHER"), 4, 64);
        assert_eq!(other, None, "another component patch");
    }

    #[test]
    fn taking_from_a_filter_slot_reduces_it_then_empties_it() {
        let held = FilterEntry {
            item: "minecraft:stone".to_owned(),
            count: 4,
            components: None,
            tag: None,
        };
        let taken = filter_slot_extract(Some(&held), "minecraft:stone", None, 3);
        let (left, came) = taken.expect("three come out");
        assert_eq!((left.map(|entry| entry.count), came), (Some(1), 3));
        let one = FilterEntry {
            count: 1,
            ..held.clone()
        };
        let taken = filter_slot_extract(Some(&one), "minecraft:stone", None, 3);
        let (left, came) = taken.expect("the last one comes out");
        assert_eq!((left, came), (None, 1), "an emptied slot holds nothing");
        assert_eq!(
            filter_slot_extract(Some(&held), "minecraft:dirt", None, 3),
            None
        );
        assert_eq!(filter_slot_extract(None, "minecraft:stone", None, 3), None);
    }

    #[test]
    fn an_empty_token_and_no_token_are_the_same_patch_when_a_click_merges() {
        // The upgrade slots build their stack without a token while a real plain
        // label stack carries the empty one; a click must still merge them.
        let stack = |components: Option<&str>| {
            Some(Stack {
                item: "minecraft:stone".to_owned(),
                count: 1,
                components: components.map(str::to_owned),
            })
        };
        let (cursor, slot) = pickup(stack(Some("")), stack(None), 64, 0);
        assert_eq!(cursor, None, "the one carried item merged into the slot");
        assert_eq!(slot.unwrap().count, 2);
        let (cursor, slot) = pickup(stack(Some("named")), stack(None), 64, 0);
        assert_eq!(
            cursor,
            stack(None),
            "a named stack swaps with a plain one instead of merging"
        );
        assert_eq!(slot, stack(Some("named")));
    }

    #[test]
    fn the_whitelist_button_turns_the_filter_around() {
        let mut label = menu_label();
        assert_eq!(label.mode, FilterMode::Blacklist, "upstream's default");
        click_menu(
            &mut label,
            MenuTarget::Whitelist,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.mode, FilterMode::Whitelist);
        click_menu(
            &mut label,
            MenuTarget::Whitelist,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.mode, FilterMode::Blacklist);
    }

    #[test]
    fn the_kind_button_cycles_the_three_carried_kinds() {
        let mut label = menu_label();
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.kind, FilterKind::Mod);
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.kind, FilterKind::Regulating);
        click_menu(
            &mut label,
            MenuTarget::Kind,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(label.kind, FilterKind::Normal, "the cycle comes round");
        click_menu(
            &mut label,
            MenuTarget::Kind,
            1,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            label.kind,
            FilterKind::Regulating,
            "the right button goes back"
        );
    }

    #[test]
    fn an_upgrade_slot_takes_only_the_labels_own_item() {
        let mut label = menu_label();
        let refused = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            held("minecraft:dirt", 1),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(refused.slot, None);
        assert_eq!(
            refused.cursor,
            held("minecraft:dirt", 1),
            "the wrong item stays on the cursor"
        );
        assert_eq!(label.amount_upgrades, 0);
        let taken = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            held(EXTRACT_LABEL_ITEM, 2),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(taken.slot, Some(held(EXTRACT_LABEL_ITEM, 2)));
        assert_eq!(label.amount_upgrades, 2);
        assert_eq!(label.paid_amount, 2);
    }

    #[test]
    fn an_upgrade_slot_pays_and_unpays_the_label_within_its_cap() {
        let mut label = menu_label();
        label.pay_amount(62);
        let full = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            held(EXTRACT_LABEL_ITEM, 5),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            full.slot,
            Some(held(EXTRACT_LABEL_ITEM, 63)),
            "the cap is 63"
        );
        assert_eq!(full.cursor, held(EXTRACT_LABEL_ITEM, 4), "the rest stays");
        let back = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(back.cursor, held(EXTRACT_LABEL_ITEM, 63));
        assert_eq!(label.amount_upgrades, 0);
        assert_eq!(label.paid_amount, 0);
        label.pay_speed(37);
        let one = click_menu(
            &mut label,
            MenuTarget::Speed,
            0,
            PICKUP,
            held(EXTRACT_LABEL_ITEM, 3),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            one.slot,
            Some(held(EXTRACT_LABEL_ITEM, 38)),
            "the speed cap is 38"
        );
        assert_eq!(one.cursor, held(EXTRACT_LABEL_ITEM, 2));
    }

    #[test]
    fn an_upgrade_slot_shows_only_the_paid_items() {
        let mut label = menu_label();
        label.set_amount(10);
        assert_eq!(label.paid_amount, 0, "the command paid for none");
        let taken = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            taken.slot,
            Some(None),
            "nothing was paid, so the slot stays empty"
        );
        assert_eq!(taken.cursor, None, "a free upgrade must not mint an item");
        assert_eq!(label.amount_upgrades, 10);
        label.set_amount(4);
        label.pay_amount(2);
        let shown = click_menu(
            &mut label,
            MenuTarget::Amount,
            1,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            shown.cursor,
            held(EXTRACT_LABEL_ITEM, 1),
            "a right click takes one"
        );
        assert_eq!(label.paid_amount, 1);
        assert_eq!(label.amount_upgrades, 5, "one paid item left the label");
    }

    #[test]
    fn an_upgrade_slot_at_its_cap_mints_no_paid_copy() {
        let mut label = menu_label();
        // The command raised the count to the cap; nothing was paid for it.
        label.set_amount(AMOUNT_UPGRADES);
        let clicked = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            PICKUP,
            held(EXTRACT_LABEL_ITEM, 5),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            clicked.slot,
            Some(None),
            "the slot shows nothing and takes nothing"
        );
        assert_eq!(
            clicked.cursor,
            held(EXTRACT_LABEL_ITEM, 5),
            "the cursor keeps its stack"
        );
        assert_eq!(
            label.paid_amount, 0,
            "a label at its cap mints no refundable copy"
        );
        assert_eq!(
            label.amount_upgrades, AMOUNT_UPGRADES,
            "the command's count stays"
        );
    }

    #[test]
    fn a_drag_over_a_capped_upgrade_slot_pays_only_what_fits() {
        let mut label = menu_label();
        label.set_amount(AMOUNT_UPGRADES);
        let cursor = held(EXTRACT_LABEL_ITEM, 6);
        let mut state = ClickState::default();
        let click =
            |label: &mut LabelConfig, target: MenuTarget, button: i32, state: &mut ClickState| {
                click_menu_state(
                    label,
                    target,
                    button,
                    QUICK_CRAFT,
                    cursor.clone(),
                    None,
                    &[],
                    &|_| 64,
                    state,
                )
            };
        click(&mut label, MenuTarget::Outside, 0, &mut state);
        click(&mut label, MenuTarget::Amount, 1, &mut state);
        click(&mut label, MenuTarget::Speed, 1, &mut state);
        let clicked = click(&mut label, MenuTarget::Outside, 2, &mut state);
        assert_eq!(
            label.paid_amount, 0,
            "the amount is full: the drag pays nothing there"
        );
        assert_eq!(label.paid_speed, 3, "the speed slot takes its share");
        assert_eq!(
            clicked.cursor,
            held(EXTRACT_LABEL_ITEM, 3),
            "what the full slot did not take stays in hand"
        );
    }

    #[test]
    fn an_inventory_click_picks_up_places_and_swaps() {
        let mut label = menu_label();
        let before = label.clone();
        let picked = click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            PICKUP,
            None,
            held("minecraft:cobblestone", 7),
            &[],
            &|_| 64,
        );
        assert_eq!(picked.cursor, held("minecraft:cobblestone", 7));
        assert_eq!(picked.slot, Some(None), "the pickup wrote the slot empty");
        let placed = click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            PICKUP,
            held("minecraft:cobblestone", 7),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(placed.cursor, None);
        assert_eq!(placed.slot, Some(held("minecraft:cobblestone", 7)));
        let swapped = click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            PICKUP,
            held("minecraft:dirt", 2),
            held("minecraft:cobblestone", 7),
            &[],
            &|_| 64,
        );
        assert_eq!(swapped.cursor, held("minecraft:cobblestone", 7));
        assert_eq!(swapped.slot, Some(held("minecraft:dirt", 2)));
        assert_eq!(label, before, "an inventory click never edits the label");
    }

    #[test]
    fn the_other_click_modes_move_nothing() {
        let mut label = menu_label();
        // Clone (3), quick craft (5) and pickup all (6) are not carried; the
        // carried modes have their own tests below.
        for mode in [3, 5, 6] {
            let before = label.clone();
            let done = click_menu(
                &mut label,
                MenuTarget::Filter(0),
                0,
                mode,
                held("minecraft:dirt", 1),
                None,
                &[],
                &|_| 64,
            );
            assert_eq!(
                done.cursor,
                held("minecraft:dirt", 1),
                "mode {mode} keeps the cursor"
            );
            assert_eq!(done.slot, None, "mode {mode} writes no slot");
            assert_eq!(label, before, "mode {mode} edits nothing");
        }
    }

    #[test]
    fn a_shift_click_pours_a_filter_stack_into_matching_then_empty_inventory_slots() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:dirt", 10);
        let mut inventory = vec![None; MENU_INVENTORY_SLOTS];
        inventory[2] = held("minecraft:dirt", 60);
        let out = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            QUICK_MOVE,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(out.slot, Some(None), "the whole entry left the grid");
        assert_eq!(
            out.moved,
            vec![
                (MENU_SLOTS + 2, held("minecraft:dirt", 64)),
                (MENU_SLOTS, held("minecraft:dirt", 6)),
            ],
            "matching stacks first, then the first empty slot"
        );
    }

    #[test]
    fn a_shift_click_from_the_inventory_fills_the_filter_grid() {
        let mut label = menu_label();
        label.entries[1] = entry("minecraft:dirt", 60);
        let mut inventory = vec![None; MENU_INVENTORY_SLOTS];
        inventory[0] = held("minecraft:dirt", 10);
        let out = click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            QUICK_MOVE,
            None,
            held("minecraft:dirt", 10),
            &inventory,
            &|_| 64,
        );
        assert_eq!(
            label.entries[1],
            entry("minecraft:dirt", 64),
            "merged first"
        );
        assert_eq!(
            label.entries[0],
            entry("minecraft:dirt", 6),
            "then the empty"
        );
        assert_eq!(out.slot, Some(None), "the inventory slot gave all it had");
    }

    #[test]
    fn a_shift_click_takes_the_paid_upgrades_back() {
        let mut label = menu_label();
        label.pay_amount(3);
        let inventory = vec![None; MENU_INVENTORY_SLOTS];
        let out = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            QUICK_MOVE,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(label.paid_amount, 0);
        assert_eq!(label.amount_upgrades, 0);
        assert_eq!(out.slot, Some(None));
        assert_eq!(out.moved, vec![(MENU_SLOTS, held(EXTRACT_LABEL_ITEM, 3))]);
    }

    #[test]
    fn a_number_key_swaps_a_filter_slot_with_the_hotbar_both_ways() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:dirt", 10);
        let mut inventory = vec![None; MENU_INVENTORY_SLOTS];
        inventory[27] = held("minecraft:cobblestone", 5);
        let out = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            SWAP,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(label.entries[0], entry("minecraft:cobblestone", 5));
        assert_eq!(out.slot, Some(held("minecraft:cobblestone", 5)));
        assert_eq!(
            out.moved,
            vec![(MENU_SLOTS + 27, held("minecraft:dirt", 10))],
            "hotbar slot 1 (button 0) took the entry"
        );
        inventory[27] = held("minecraft:dirt", 10);
        let back = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            SWAP,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(label.entries[0], entry("minecraft:dirt", 10));
        assert_eq!(
            back.moved,
            vec![(MENU_SLOTS + 27, held("minecraft:cobblestone", 5))]
        );
    }

    #[test]
    fn a_hotbar_label_item_pays_an_upgrade_slot_and_comes_back() {
        let mut label = menu_label();
        let mut inventory = vec![None; MENU_INVENTORY_SLOTS];
        inventory[27] = held(EXTRACT_LABEL_ITEM, 3);
        let paid = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            SWAP,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(label.paid_amount, 3);
        assert_eq!(label.amount_upgrades, 3);
        assert_eq!(paid.moved, vec![(MENU_SLOTS + 27, None)]);
        inventory[27] = None;
        let taken = click_menu(
            &mut label,
            MenuTarget::Amount,
            0,
            SWAP,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(label.paid_amount, 0);
        assert_eq!(label.amount_upgrades, 0);
        assert_eq!(
            taken.moved,
            vec![(MENU_SLOTS + 27, held(EXTRACT_LABEL_ITEM, 3))]
        );
    }

    #[test]
    fn a_number_key_swaps_two_inventory_slots() {
        let mut label = menu_label();
        let mut inventory = vec![None; MENU_INVENTORY_SLOTS];
        inventory[0] = held("minecraft:dirt", 4);
        inventory[27] = held("minecraft:cobblestone", 2);
        let out = click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            SWAP,
            None,
            held("minecraft:dirt", 4),
            &inventory,
            &|_| 64,
        );
        assert_eq!(out.slot, Some(held("minecraft:cobblestone", 2)));
        assert_eq!(
            out.moved,
            vec![(MENU_SLOTS + 27, held("minecraft:dirt", 4))]
        );
        assert_eq!(
            label,
            menu_label(),
            "the label is never edited from the inventory"
        );
    }

    #[test]
    fn a_drop_takes_one_then_the_whole_stack_out_of_a_filter_slot() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:dirt", 10);
        let one = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            THROW,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            one.dropped,
            vec![Stack {
                item: "minecraft:dirt".to_owned(),
                count: 1,
                components: None,
            }]
        );
        assert_eq!(one.slot, Some(held("minecraft:dirt", 9)));
        assert_eq!(label.entries[0], entry("minecraft:dirt", 9));
        let all = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            1,
            THROW,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(all.dropped[0].count, 9);
        assert_eq!(all.slot, Some(None));
        assert_eq!(label.entries[0], None);
    }

    #[test]
    fn a_drop_with_a_carried_cursor_moves_nothing() {
        let mut label = menu_label();
        label.entries[0] = entry("minecraft:dirt", 10);
        label.paid_amount = 3;
        let carried = held("minecraft:stone", 5);
        for target in [
            MenuTarget::Filter(0),
            MenuTarget::Amount,
            MenuTarget::Inventory(0),
        ] {
            for button in [0, 1] {
                let done = click_menu(
                    &mut label,
                    target,
                    button,
                    THROW,
                    carried.clone(),
                    held("minecraft:dirt", 4),
                    &[held("minecraft:stone", 2)],
                    &|_| 64,
                );
                assert_eq!(done.dropped, Vec::new(), "{target:?} button {button} threw");
                assert_eq!(done.slot, None, "{target:?} button {button} wrote a slot");
                assert_eq!(done.cursor, carried);
                assert_eq!(label.entries[0], entry("minecraft:dirt", 10));
                assert_eq!(label.paid_amount, 3);
            }
        }
    }

    #[test]
    fn a_drop_outside_throws_the_cursor() {
        let mut label = menu_label();
        let one = click_menu(
            &mut label,
            MenuTarget::Outside,
            0,
            THROW,
            held("minecraft:dirt", 5),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(one.cursor, held("minecraft:dirt", 4));
        assert_eq!(one.dropped[0].count, 1);
        let all = click_menu(
            &mut label,
            MenuTarget::Outside,
            1,
            THROW,
            held("minecraft:dirt", 4),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(all.cursor, None);
        assert_eq!(all.dropped[0].count, 4);
    }

    #[test]
    fn the_button_slots_move_nothing_in_the_new_modes() {
        for mode in [QUICK_MOVE, SWAP, THROW] {
            let mut label = menu_label();
            let before = label.clone();
            let done = click_menu(
                &mut label,
                MenuTarget::Whitelist,
                0,
                mode,
                held("minecraft:dirt", 1),
                None,
                &[],
                &|_| 64,
            );
            assert_eq!(done.cursor, held("minecraft:dirt", 1), "mode {mode}");
            assert_eq!(done.slot, None, "mode {mode}");
            assert!(
                done.moved.is_empty() && done.dropped.is_empty(),
                "mode {mode}"
            );
            assert_eq!(label, before, "mode {mode}");
        }
    }

    // --- components in the filter (ItemStack.isSameItem vs FluidStack.isFluidEqual) ---

    #[test]
    fn an_entry_with_components_matches_only_that_stack() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = named_entry("minecraft:stone", 1, "named");
        assert!(
            label.passes_filter_stack("minecraft:stone", Some("named"), &|_, _| false),
            "the entry's own stack passes"
        );
        assert!(
            !label.passes_filter_stack("minecraft:stone", None, &|_, _| false),
            "a plain stack is not the named one"
        );
        assert!(
            !label.passes_filter_stack("minecraft:stone", Some("other"), &|_, _| false),
            "another patch is not the named one"
        );
    }

    #[test]
    fn an_entry_without_components_keeps_matching_by_item() {
        // Upstream's item filter compares item identity only (ItemStack.isSameItem):
        // an entry made by the command carries no components and keeps that rule.
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = entry("minecraft:stone", 1);
        assert!(label.passes_filter_stack("minecraft:stone", None, &|_, _| false));
        assert!(label.passes_filter_stack("minecraft:stone", Some("named"), &|_, _| false));
        assert!(!label.passes_filter_stack("minecraft:dirt", None, &|_, _| false));
    }

    #[test]
    fn a_tag_entry_matches_members_whatever_their_components() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.kind = FilterKind::Tag;
        label.entries[0] = named_entry("minecraft:logs", 1, "named");
        let in_logs =
            |item: &str, tag: &str| item == "minecraft:oak_log" && tag == "minecraft:logs";
        assert!(
            label.passes_filter_stack("minecraft:oak_log", Some("any"), &in_logs),
            "a tag entry asks the tag service, not the components"
        );
    }

    #[test]
    fn a_plan_from_a_componented_entry_carries_those_components_for_the_move() {
        let mut label = config();
        label.mode = FilterMode::Whitelist;
        label.entries[0] = named_entry("minecraft:stone", 1, "named");
        let source = [named_slot("minecraft:stone", 3, "named")];
        let plan = label.plan(&source, &[]).expect("the named stack passes");
        assert_eq!(
            plan.components.as_deref(),
            Some("named"),
            "the move filter must be as exact as the filter that planned it"
        );
        // A tokenless entry keeps the id-only move it always had.
        label.entries[0] = entry("minecraft:stone", 1);
        assert_eq!(label.plan(&source, &[]).unwrap().components, None);
    }

    #[test]
    fn an_exact_count_entry_gathers_only_slots_with_its_components() {
        let mut label = config();
        label.kind = FilterKind::ExactCount;
        label.mode = FilterMode::Whitelist;
        label.amount_upgrades = 63;
        label.entries[0] = named_entry("minecraft:stone", 20, "named");
        // Twenty stone exist, but only ten of them carry the entry's components.
        let source = [
            named_slot("minecraft:stone", 10, "named"),
            slot("minecraft:stone", 10),
        ];
        assert!(
            label.plan(&source, &[]).is_none(),
            "the gather may not count a stack the entry does not name"
        );
        let source = [named_slot("minecraft:stone", 20, "named")];
        assert_eq!(label.plan(&source, &[]).unwrap().amount, 20);
    }

    #[test]
    fn a_label_saves_entry_components_and_reads_an_old_text() {
        let mut label = config();
        label.entries[3] = named_entry("minecraft:stone", 5, "0a1b");
        let text = label.encode();
        assert_eq!(
            LabelConfig::decode(&text).and_then(|back| back.entries[3].clone()),
            label.entries[3],
            "the entry's components survive the saved text"
        );
        // A text written before this version has no `;token` and decodes as before.
        let old = "mode=blacklist\nkind=normal\nflow=extract\namount=0\nspeed=0\npaid_amount=0\npaid_speed=0\nslot0=minecraft:stone,5";
        let back = LabelConfig::decode(old).expect("an old text still reads");
        assert_eq!(back.entries[0], entry("minecraft:stone", 5));
    }

    #[test]
    fn the_menu_grid_keeps_the_components_of_the_stack_put_in_it() {
        let mut label = menu_label();
        let named = Stack {
            item: "minecraft:stone".to_owned(),
            count: 4,
            components: Some("named".to_owned()),
        };
        click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            Some(named.clone()),
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.components.clone()),
            Some("named".to_owned()),
            "the grid slot holds the exact stack"
        );
        let back = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            PICKUP,
            None,
            None,
            &[],
            &|_| 64,
        );
        assert_eq!(
            back.cursor,
            Some(named),
            "the stack comes back as it went in"
        );
    }

    #[test]
    fn a_shift_click_keeps_a_stacks_components_when_it_moves() {
        let mut label = menu_label();
        let named = Stack {
            item: "minecraft:stone".to_owned(),
            count: 4,
            components: Some("named".to_owned()),
        };
        let inventory = [Some(named.clone())];
        click_menu(
            &mut label,
            MenuTarget::Inventory(0),
            0,
            QUICK_MOVE,
            None,
            None,
            &inventory,
            &|_| 64,
        );
        assert_eq!(
            label.entries[0]
                .as_ref()
                .and_then(|entry| entry.components.clone()),
            Some("named".to_owned()),
            "a shifted stack lands with its components"
        );
        let back = click_menu(
            &mut label,
            MenuTarget::Filter(0),
            0,
            QUICK_MOVE,
            None,
            None,
            &[None],
            &|_| 64,
        );
        assert_eq!(
            back.moved.first().and_then(|(_, stack)| stack.clone()),
            Some(named),
            "and comes back with them"
        );
    }

    // --- the client billboard (gap 5) ---

    #[test]
    fn a_billboard_covers_its_face_just_outside_it() {
        for face in Face::ALL {
            let key = LabelKey {
                pos: [10, 64, -3],
                face,
            };
            let board = key.billboard();
            let normal = face.offset().map(f64::from);
            let face_centre = [
                10.5 + normal[0] * 0.5,
                64.5 + normal[1] * 0.5,
                -2.5 + normal[2] * 0.5,
            ];
            let centre = board.centre();
            for axis in 0..3 {
                let want = face_centre[axis] + normal[axis] * BILLBOARD_OFFSET;
                assert!(
                    (centre[axis] - want).abs() < 1e-6,
                    "{face:?}: the billboard centre {centre:?} is not the face centre, {want} out"
                );
            }
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                let corner = board.corner(x, y);
                let off: f64 = (0..3)
                    .map(|axis| (corner[axis] - face_centre[axis]) * normal[axis])
                    .sum();
                assert!(
                    (off - BILLBOARD_OFFSET).abs() < 1e-6,
                    "{face:?}: the corner ({x}, {y}) is {off} off the face"
                );
            }
        }
    }

    #[test]
    fn a_billboard_is_one_face_wide_and_looks_out_of_it() {
        for face in Face::ALL {
            let board = LabelKey {
                pos: [0, 0, 0],
                face,
            }
            .billboard();
            let t = board.transform;
            let right = [t[0], t[4], t[8]];
            let up = [t[1], t[5], t[9]];
            let (r, u) = (right.map(f64::from), up.map(f64::from));
            let front = [
                r[1] * u[2] - r[2] * u[1],
                r[2] * u[0] - r[0] * u[2],
                r[0] * u[1] - r[1] * u[0],
            ];
            let length = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!(
                (length(right) - BILLBOARD_SIZE).abs() < 1e-6,
                "{face:?}: the billboard is {} wide",
                length(right)
            );
            assert!(
                (length(up) - BILLBOARD_SIZE).abs() < 1e-6,
                "{face:?}: the billboard is {} tall",
                length(up)
            );
            let normal = face.offset().map(f64::from);
            let dot: f64 = (0..3).map(|axis| front[axis] * normal[axis]).sum();
            assert!(
                dot > 0.0,
                "{face:?}: the billboard's front {front:?} does not look out of {normal:?}"
            );
        }
    }

    #[test]
    fn every_label_in_the_store_lists_its_flow_and_billboard() {
        let mut store = LabelStore::default();
        let mut extract = config();
        extract.flow = LabelFlow::Extract;
        store.insert(
            LabelKey {
                pos: [1, 2, 3],
                face: Face::Up,
            },
            extract,
        );
        let mut fluid = config();
        fluid.flow = LabelFlow::FluidInsert;
        store.insert(
            LabelKey {
                pos: [1, 2, 3],
                face: Face::West,
            },
            fluid,
        );
        let listed = billboards(&store);
        assert_eq!(listed.len(), 2, "one billboard per label");
        assert_eq!(listed[0].0, LabelFlow::Extract);
        assert_eq!(
            listed[0].1,
            LabelKey {
                pos: [1, 2, 3],
                face: Face::Up
            }
            .billboard()
        );
        assert_eq!(listed[1].0, LabelFlow::FluidInsert);
        assert_eq!(
            listed[1].1,
            LabelKey {
                pos: [1, 2, 3],
                face: Face::West
            }
            .billboard()
        );
    }

    // --- where the billboard lands on the picture ---

    /// A flat 1x1 square facing south with its bottom-left corner one half
    /// block below and left of `centre`.
    fn flat_board(centre: [f64; 3]) -> Billboard {
        Billboard {
            origin: [centre[0] - 0.5, centre[1] - 0.5, centre[2]],
            transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        }
    }

    fn camera_ahead() -> Camera {
        Camera {
            eye: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov: 70.0,
            size: [1280, 720],
        }
    }

    #[test]
    fn a_billboard_straight_ahead_lands_in_the_middle_of_the_picture() {
        let rect = flat_board([0.0, 0.0, 2.0])
            .screen_rect(&camera_ahead())
            .unwrap();
        // tan(35 deg) = 0.700208; 1280/720 wide: +-0.5 at depth 2 is
        // +-0.200833 of the half width and +-0.357037 of the half height.
        let want = [511.467, 231.467, 768.533, 488.533];
        for axis in 0..4 {
            assert!(
                (rect[axis] - want[axis]).abs() < 0.01,
                "axis {axis}: {} is not {}",
                rect[axis],
                want[axis]
            );
        }
    }

    #[test]
    fn a_billboard_behind_the_camera_has_no_screen_rect() {
        let behind = flat_board([0.0, 0.0, -2.0]).screen_rect(&camera_ahead());
        assert_eq!(behind, None);
    }

    #[test]
    fn turning_the_camera_moves_a_billboard_across_the_picture() {
        let board = flat_board([0.0, 0.0, 2.0]);
        let straight = board.screen_rect(&camera_ahead()).unwrap();
        let turned_camera = Camera {
            yaw: 10.0,
            ..camera_ahead()
        };
        let turned = board.screen_rect(&turned_camera).unwrap();
        assert!(
            turned[0] < straight[0] && turned[2] < straight[2],
            "{turned:?} did not move left of {straight:?}"
        );
    }

    #[test]
    fn a_farther_billboard_covers_fewer_pixels() {
        let near = flat_board([0.0, 0.0, 2.0])
            .screen_rect(&camera_ahead())
            .unwrap();
        let far = flat_board([0.0, 0.0, 4.0])
            .screen_rect(&camera_ahead())
            .unwrap();
        assert!(
            (far[2] - far[0]) < (near[2] - near[0]),
            "the far square {} is not smaller than the near one {}",
            far[2] - far[0],
            near[2] - near[0]
        );
    }

    #[test]
    fn the_face_of_a_label_projects_around_the_crosshair() {
        // The e2e's geometry: a player at (200.5, 101, 8.5) looking east at
        // the west face of the chest at (202, 101, 8); the eye is 1.62 over
        // the feet and the face's centre is 1.12 below it, 1.5 away.
        let camera = Camera {
            eye: [200.5, 102.62, 8.5],
            yaw: -90.0,
            pitch: (1.12f64).atan2(1.5).to_degrees(),
            fov: 70.0,
            size: [1280, 720],
        };
        let key = LabelKey {
            pos: [202, 101, 8],
            face: Face::West,
        };
        let rect = key.billboard().screen_rect(&camera).unwrap();
        // The face's four corners are asymmetric on the picture (the near ones
        // spread wider), so the rectangle is compared whole, then its centre
        // across is the crosshair's. The billboard sits 0.001 off the face, so
        // its rectangle is a hair wider than the face plane's.
        let want = [476.478, 229.168, 803.522, 455.049];
        for axis in 0..4 {
            assert!(
                (rect[axis] - want[axis]).abs() < 0.01,
                "axis {axis}: {} is not {}",
                rect[axis],
                want[axis]
            );
        }
        let centre_x = (rect[0] + rect[2]) / 2.0;
        assert!(
            (centre_x - 640.0).abs() < 1.0,
            "the face is not centred across the picture: {rect:?}"
        );
        assert!(
            rect[0] > 0.0 && rect[2] < 1280.0 && rect[1] > 0.0 && rect[3] < 720.0,
            "the face leaves the picture: {rect:?}"
        );
    }

    // --- the client half: the label's own screen over the stock chest screen ---

    #[test]
    fn a_menu_title_names_its_label_and_reads_back() {
        let key = LabelKey {
            pos: [202, 101, -8],
            face: Face::Up,
        };
        assert_eq!(menu_title(key), "Transfer Label: 202, 101, -8 up");
        assert_eq!(label_from_title(&menu_title(key)), Some(key));
        assert_eq!(label_from_title("Chest"), None);
        assert_eq!(label_from_title("Transfer Label: 202, 101"), None);
        assert_eq!(label_from_title("Transfer Label: 202, 101, -8 aside"), None);
    }

    #[test]
    fn the_wheel_steps_items_by_one_and_fluids_by_a_bucket() {
        assert_eq!(wheel_step(false, 1), 1);
        assert_eq!(wheel_step(false, 10), 10);
        assert_eq!(wheel_step(true, 1), FLUID_TRANSFER_MULTIPLIER);
        assert_eq!(wheel_step(true, 10), FLUID_TRANSFER_MULTIPLIER * 10);
        assert_eq!(
            wheel_step(false, 0),
            1,
            "a multiplier below one is one notch"
        );
    }

    #[test]
    fn the_step_button_cycles_one_ten_a_hundred() {
        assert_eq!(next_multiplier(1), 10);
        assert_eq!(next_multiplier(10), 100);
        assert_eq!(next_multiplier(100), 1);
        assert_eq!(step_label(10), "Wheel step: x10");
    }

    #[test]
    fn the_first_step_button_click_steps_to_ten() {
        // The multiplier's state starts unset (0), which the button shows and
        // the wheel reads as x1: the first click must give x10, never leave
        // the button reading x1 as if the click had been lost.
        assert_eq!(next_multiplier(0), 10);
        assert_eq!(step_label(0), "Wheel step: x1");
    }

    // --- the multiplier is the open menu's, not the session's ---

    fn key_at(z: i32) -> LabelKey {
        LabelKey {
            pos: [202, 101, z],
            face: Face::Up,
        }
    }

    #[test]
    fn a_menu_that_opens_starts_the_wheel_step_at_one() {
        assert_eq!(
            multiplier_after_screen(100, None, Some(key_at(-8))),
            1,
            "a fresh label menu must not inherit the last one's x100"
        );
    }

    #[test]
    fn reopening_the_same_label_starts_the_wheel_step_at_one() {
        // Closed (None) and reopened on the same label: still a fresh menu.
        assert_eq!(
            multiplier_after_screen(100, Some(key_at(-8)), None),
            100,
            "closing alone changes nothing the player can see"
        );
        assert_eq!(multiplier_after_screen(100, None, Some(key_at(-8))), 1);
    }

    #[test]
    fn a_menu_that_stays_open_keeps_its_wheel_step() {
        // The step button's x10 must survive the next client tick, or the
        // button could never be used.
        assert_eq!(
            multiplier_after_screen(10, Some(key_at(-8)), Some(key_at(-8))),
            10
        );
    }

    #[test]
    fn a_menu_on_another_label_starts_the_wheel_step_at_one() {
        assert_eq!(
            multiplier_after_screen(10, Some(key_at(-8)), Some(key_at(-10))),
            1
        );
    }

    #[test]
    fn a_wheel_notch_steps_only_the_entry_it_names() {
        let mut label = config();
        label.entries[0] = entry("minecraft:stone", 4);
        assert_eq!(label.step_entry(0, 1), Some(5));
        assert_eq!(label.step_entry(0, -3), Some(2));
        assert_eq!(
            label.step_entry(0, -9),
            Some(1),
            "an entry never drops below one"
        );
        assert_eq!(label.step_entry(1, 1), None, "an empty slot names no entry");
        assert_eq!(label.entries[0].as_ref().map(|e| e.count), Some(1));
    }

    #[test]
    fn a_wheel_notch_keeps_the_entry_it_steps() {
        let mut label = config();
        label.entries[2] = named_entry("minecraft:stone", 4, "token");
        assert_eq!(label.step_entry(2, 1), Some(5));
        assert_eq!(
            label.entries[2]
                .as_ref()
                .and_then(|e| e.components.as_deref()),
            Some("token"),
            "the wheel never drops a component token"
        );
        label.entries[3] = tagged_entry("minecraft:lava", 1000, "minecraft:lava");
        assert_eq!(label.step_entry(3, -1), Some(999));
        assert_eq!(
            label.entries[3].as_ref().and_then(|e| e.tag.as_deref()),
            Some("minecraft:lava"),
            "the wheel never drops a tag extra"
        );
    }

    #[test]
    fn the_step_command_names_the_slot_and_the_signed_step() {
        let key = LabelKey {
            pos: [1, 2, 3],
            face: Face::West,
        };
        assert_eq!(
            step_command(key, 4, -10),
            "transfer_labels step 1 2 3 west 4 -10"
        );
        assert_eq!(
            Command::parse(&words(&step_command(key, 4, -10))),
            Ok(Command::Step {
                key,
                slot: 4,
                by: -10
            })
        );
    }

    #[test]
    fn the_step_button_sits_in_the_panel_and_hit_tests() {
        let panel = [10.0, 20.0, 176.0, 222.0];
        let rect = step_button(panel);
        assert!(rect[0] >= panel[0] && rect[1] >= panel[1]);
        assert!(rect[0] + rect[2] <= panel[0] + panel[2]);
        assert!(in_rect(rect, [rect[0] + 1.0, rect[1] + 1.0]));
        assert!(!in_rect(rect, [rect[0] - 1.0, rect[1]]));
        assert!(!in_rect(rect, [rect[0], rect[1] + rect[3]]));
    }
}
