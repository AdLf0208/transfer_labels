# Transfer Labels for Horizon

A Horizon native port of [Transfer Labels](https://github.com/Buuz135/Transfer-Labels)
by Buuz135 (MIT), Minecraft Java 1.21.1 NeoForge → Horizon (Minecraft 26.3).

A label sticks to a block face and, on its own tick, moves items or fluids
between the block it is attached to and the block on the other side of that
face.

This is a **flat SDK package** (mod API `0.2`): one `.hmod` carries the code
(`src/`) and the items' content (`assets/`, `data/`) together.

## What this port does

- **`transfer_labels:itemstack_extract_transfer_label`** — craft it (redstone
  over a wooden chest over a hopper, 2 per grid), right-click a block face with
  it to attach it, and it pulls from that block into the container across the
  face.
- **`transfer_labels:itemstack_insert_transfer_label`** — the same label the
  other way round (hopper over a chest over redstone, 2 per grid): it pushes from
  the block across the face *into* the block it is stuck to. The two shapeless
  conversions turn one label into the other.
- **`transfer_labels:fluidstack_extract_transfer_label`** and
  **`..._fluidstack_insert_transfer_label`** — the same two directions for
  fluids, through the fluid capability (bucket over hopper / redstone grids, 2
  per grid), with their own two shapeless conversions. They move millibuckets:
  100 per unit of the amount rule, so a whole bucket at `amount 9`; a destination
  that takes whole levels only (a cauldron) gets what its levels hold.
- One item every 20 game ticks; `speed` upgrades shorten the interval to a tick
  at 38, `amount` upgrades raise the haul to 64 items an operation.
- A 20-slot filter: whitelist or blacklist (blacklist by default), matching the
  same id (`normal`), the same namespace (`mod`), keeping a count on the
  destination (`regulating`, at most four items an operation; fluids have no
  such cap, as upstream), the item's/fluid's tags (`tag`: the entry names a
  tag, e.g. `minecraft:logs`, and every member matches; a stack put in the grid
  keeps one of its own tags beside it - a bucket in a fluid label's grid the
  fluid's, an item the item's - and the entry matches that tag's members, while
  a click on the kind button scrolls it to the next tag of that item's list,
  a right click to the previous one) or an
  exact number
  (`exact_count`: the entry names an item and a number; one operation moves
  exactly that many, gathered across the source's slots, and inserts them all
  or nothing - a destination that refuses one entry's exact insert is not the
  end, the next source slot is tried, as upstream keeps walking its slots). An entry made from a real stack in the menu - a plain stack
  too - names exactly that stack, which the `exact_count` gather and the
  `regulating` destination count both read; an entry made by the command names
  no components and keeps the item rule. In a fluid label's grid a bucket names
  the fluid it holds (`1,000` mB), which is the number the `regulating` and
  `exact_count` kinds read, and the ghost click keeps the bucket in hand; the
  grid slot draws that bucket, since a fluid id is no item. A bucket
  shift-clicked in from the player's inventory names its fluid the same way,
  and a number key over a grid slot names the fluid of that hotbar stack into
  the hovered slot, keeping the stack.
- Labels are level state, saved with the world, and remember which way they move
  items.
- Left-click a label with a label in hand to take it back: it returns the item it
  was attached with plus the copies its upgrades stand for.
- **`transfer_labels:label_accessor`** opens a label's menu: right-click the
  labelled face with it (or with any label in hand) and the label's own menu
  (`transfer_labels:label_menu`, a menu type this mod declares) shows the filter
  grid, the whitelist and filter-kind buttons and the amount and speed upgrade
  slots, which hold copies of the label item. Its screen is laid out by the mod
  and drawn by the game. The filter grid is backed with the label's own saved
  storage, so a grid slot moves its entry as a vanilla slot does, one entry per
  slot. A click moves nothing by itself: the mod's menu handler edits the label,
  and closing the menu keeps every change. Every click mode the screen sends is
  handled: plain picks and places, shift-click between the inventory and the
  label's slots, number-key swaps, drops, the creative middle-click clone, the
  double-click gather and quick-craft drags. A drop over a slot moves nothing
  while the cursor carries a stack (vanilla's own throw arm needs an empty
  cursor); outside the menu the carried stack drops. A quick-craft drag that crosses the
  upgrade slots pays the copies it spreads there, up to each slot's cap (63
  amount, 38 speed); a slot at its cap takes nothing from the drag.
- **The mod's own client half** is drawn over that menu, for what the stock
  screen cannot express: every entry's number, a fluid entry as the fluid itself
  (not its bucket), and a step button. The mouse wheel over a filter slot steps
  that entry's number (`/transfer_labels step`), and the step button cycles the
  wheel's step (x1, x10, x100). A menu that opens starts the step at x1: the
  multiplier belongs to the open menu, never to the session.
- Each label's **billboard** is drawn on the face it covers, as upstream draws
  it: the label item's own texture on the whole face, just off it, full bright.
  The labels travel to the client with the level's saved attachment, and the
  world drawing goes through `submit_custom_geometry` with one standalone model
  per label item.

## Commands

```
/transfer_labels list [page]
/transfer_labels info   <x> <y> <z> <face>
/transfer_labels filter <x> <y> <z> <face> <whitelist|blacklist>
/transfer_labels type   <x> <y> <z> <face> <normal|regulating|mod|tag|exact_count>
/transfer_labels entry  <x> <y> <z> <face> <slot 0..19> <item> [count]
/transfer_labels clear  <x> <y> <z> <face> <slot>
/transfer_labels step   <x> <y> <z> <face> <slot> <by>
/transfer_labels amount <x> <y> <z> <face> <0..63>
/transfer_labels speed  <x> <y> <z> <face> <0..38>
/transfer_labels remove <x> <y> <z> <face>
```

`info` prints the label's flow (`extract`, `insert`, `fluid_extract` or
`fluid_insert`), filter, upgrades, the interval it runs at and what its
destination holds.

A label comes off when the block it is stuck to is broken or replaced by a
block that no longer holds what it moves (a cauldron that changes its contents
keeps it, a chest replaced by stone loses it); a state-only change keeps it.

## Not yet ported

A separate window of the mod's own beyond that menu: a native mod screen cannot carry a menu at
this pin (the client asks a blockless content menu for its layout instead), so the menu's screen is
the layout the mod declares and the client half is drawn over it. The label's own click shape: the pin has no hook that adds a hit shape for a
non-block, so a label on a face a block covers cannot be clicked (upstream ray
traces the label's thin shape). See [`notes.md`](notes.md) for each
gap and why it is one.

## Installing

One file: `transfer_labels.hmod`. The launcher builds it against the game build
its manifest pins (`[native]` in `horizon-mod.toml`).

## Layout

| Path | What |
|---|---|
| `horizon-mod.toml` | the only manifest and the only identity: id, version, `api = "0.2"`, side, capabilities, the `[native]` pins |
| `Cargo.toml` | one crate; its only dependency is `horizon-mod-api` from the SDK the tool fetches into `.horizon/` |
| `src/runtime.rs` | the pure rules (flow, rate, amount, filter, saved text, command grammar, the menu's click rules, the billboard's place and its screen rectangle, the client half's rules, the wheel's step and its per-menu reset) and their 156 tests |
| `src/lib.rs` | the one `impl mod_api::Hooks`: the level tick, the two clicks, the menu, the command, the client billboard, the client half, and its 18 glue tests |
| `assets/`, `data/` | the five items, their models/textures/lang, nine recipes, creative tab and tags |
| `tools/e2e.sh`, `tools/parse_info.py`, `tools/craft_labels.py`, `tools/face_crop.py` | the in-game scenario, its reply parser, the crafting-table check and the face's screen rectangle |
| `FINDINGS.md` | what the jar and the upstream source contain |
| `notes.md` | scope, gaps, hooks, the migration recipe, verification |

## Building

The slice pipeline is GitHub-hosted (Tier G primary): `ports/tools/gh-slice.sh
prepare|dispatch|watch-bg|await|mirror transfer_labels` runs fmt, clippy, the tests,
the package build (checked and `fits` against the pin) and the full e2e on
`test/github-actions-transfer_labels`, and `mirror` deploys the built
`transfer_labels.hmod` back to this folder. `cargo horizon-mod` fetches the
pinned SDK into `.horizon/sdk/` in the workflow; the delivered file is
`transfer_labels.hmod` here.

## Licence

MIT (see `LICENSE`, `LICENSE-NOTICE.md`, both inside the package). Published on
the Horizon mod registry as `transfer_labels` (owner AdLf0208).
