#!/usr/bin/env bash
# In-game check for Transfer Labels: the two item-stack labels on a block face move
# items between that block and the container across the face, on their own tick, at
# the jar's rate and under the jar's filter rules; every carried recipe crafts.
#
# Every mod command is typed with `ctl chat "/cmd"` because `ctl command` runs
# the console path and bypasses the native `perform_command` hook.
#
# The End, in the void at x=200 (away from the central island, its dragon egg and
# the ambient item entities of a generated level). Each case owns a column: a
# chest at y=101 and one at y=102. A label is attached *before* the second block is
# placed, because a label sits on the face between the two blocks and that face is
# covered afterwards — the upstream label is clicked through its own thin voxel
# shape, which this slice does not draw.
#
# Default run:
#  A  a full chest under an empty one, with no label, moves nothing over 40 ticks
#     (the control: the harness tells "no label" from "label").
#  Y  the menu's clone, pickup-all and quick-craft click modes: a double click
#     gathers two 4-stacks into 8 on the cursor, a middle click clones a slot at
#     the item's full size (the pin's CLONE) without using it, and a drag of six
#     spreads 2/2/2 over the three slots it crosses. SELFTEST=1 asserts the
#     gathered stack stayed off the cursor (must FAIL).
#  X  the label's billboard is drawn on the face it covers: the frame with the
#     label and the frame after its removal differ in the face's part of the
#     picture, while two unlabelled frames agree (so the picture is still).
#     SELFTEST=1 asserts the billboard is absent (must FAIL).
#  W  a refused exact insert falls through to a later source slot: the
#     destination has no room for the first entry's 32 stone but 20 for the
#     second entry's 16 dirt, so the dirt moves and the stone stays (upstream
#     continues past a refused exact insert). SELFTEST=1 asserts the refusal
#     ended the activation (must FAIL).
#  U  an exact entry made from a plain stack names that exact stack: the source
#     holds 16 named in slot 0 and 16 plain in slot 1, and only the plain 16
#     move while the named stay (an id-only gather would take the named first);
#     a command-made entry (no token) then takes the named too. SELFTEST=1
#     asserts the named moved (must FAIL).
#  V  a regulating entry counts only the stack it names: the destination holds
#     16 plain stone, the entry wants 20 of a named stack, and it fills to 20
#     named (36 on the destination) instead of stopping at 4 (20).
#  T  an oak log clicked into the grid of a `tag` label keeps one of its own tags
#     (shown in the info line): the kind button then scrolls the entry to the
#     next tag of the item's list (the info line changes), and the label moves
#     the members of that tag (an oak log and an oak wood) while a stone and an
#     oak leaf (a member of the first tag only) stay. SELFTEST=1 asserts the
#     tag did not change (must FAIL).
#  S  a bucket clicked into the grid of a `tag` label names the fluid and keeps
#     one of the fluid's own tags beside it (shown in the info line): a lava
#     bucket then crosses a whole lava cauldron, while a tag the lava is not in
#     moves nothing (the second window proves the filter is not vacuous).
#     SELFTEST=1 asserts the tag entry moved no lava (must FAIL).
#  R  a bucket clicked into a fluid label's menu grid names the fluid it holds
#     and the grid slot draws that bucket (never the fluid's name, which is no
#     item): a water-bucket entry moves no lava (the differential), a lava-bucket
#     entry crosses the whole level, and `info` names each entry. An empty-cursor
#     click clears the entry and the slot empties with it. SELFTEST=1 asserts the
#     grid slot is empty while the entry is set (must FAIL).
#  Q  the fluid filter's two remaining kinds on a cauldron: `type tag` with an
#     entry naming a fluid tag the lava is in moves the whole level at amount 9,
#     while a tag it is not in moves nothing (and a second activation proves the
#     filter is not vacuous); `type exact_count` with an entry of 1500 mB moves
#     nothing (above the 1000 mB budget, then above what the source holds at a
#     1600 mB budget), and an entry of 1000 mB moves exactly one lava level in
#     one activation. SELFTEST=1 asserts the non-member fluid tag moved lava
#     (must FAIL).
#  P  a filter entry made from a named stone (through the menu) names exactly that
#     stack: only the named stone moves while the plain one stays; a command-made
#     entry carries no components and matches both. SELFTEST=1 asserts the plain
#     stone moved for the named entry (must FAIL).
#  M  the label's menu: the accessor opens it as the stock chest screen (title and
#     54 + 36 slots read back); the filter grid takes a stack and gives it back,
#     the whitelist button turns the filter around, the kind button cycles, and
#     the amount/speed upgrade slots hold label items that drive the label's
#     amount, speed and interval (5 -> 4 amount, 2 speed, interval 19) and stay
#     after the menu closes. SELFTEST=1 asserts the whitelist did NOT turn (must FAIL).
#  B  an extract label on the top face moves exactly one item per 20 game ticks: the
#     items gained equal floor(T1/20) - floor(T0/20) over a 200-tick window.
#  C  a whitelist naming dirt moves no cobblestone over 60 ticks; naming
#     cobblestone moves it (the filter is not vacuous).
#  N  the tag filter: an oak log moves only when the entry names a tag it is in
#     (minecraft:logs), not one it is not in (minecraft:planks); a blacklist of
#     the same tag stops it. SELFTEST=1 asserts the non-matching tag moved (must FAIL).
#  O  the exact-count filter: a source holding 32 stone in two slots moves nothing
#     for an entry of 40 (it cannot be gathered), exactly 32 for an entry of 32 (one
#     activation, the source emptied), and nothing into a destination with 20 free
#     (the insert is all-or-nothing); the normal kind then moves 20 there.
#     SELFTEST=1 asserts the 40-entry moved (must FAIL).
#  D  speed 38 makes the interval one tick: the items gained equal the ticks
#     between the two reads.
#  E  amount 63 moves 64 items in one operation (at most three ticks pass).
#  F  a regulating entry of 10 never moves more than four at once even with
#     amount 63, and stops at exactly 10 on the destination.
#  G  left-clicking a label with a label item in hand removes it, gives the label
#     back, and leaves the block standing (in creative an uncancelled click
#     would break it).
#  G2 an edit from out of reach is refused and changes nothing;
#  G3 `list` prints one page with a header, never the whole level.
#  I  the insert label is the opposite rule on the same geometry: stuck to the
#     upper chest's bottom face it fills that chest from the lower one, at the same
#     rate and without losing or duplicating an item; two chests with no label move
#     nothing, and an extract label in the same geometry moves nothing either (it
#     pulls from the empty labelled chest), so the flow is pinned both ways.
#  H  the label survives a save and a relaunch of the same world, and keeps
#     moving items afterwards (the level attachment's codec) — including the insert
#     label's saved flow.
#  J  every carried recipe (extract, insert, and the two shapeless conversions)
#     crafts in a real crafting table, with the output id and count and the
#     ingredient consumption asserted; a control grid makes nothing.
#  L  (runs first) a label dies with its block: breaking the labelled chest
#     leaves no label on its face while a neighbouring label survives, a
#     state-only change of the same block keeps its label and replacing the
#     block loses it. CLEANUP_SELFTEST=1 asserts the stale label instead (must FAIL).
#
# FORMAT (2026-11-18): this port is one flat SDK package, so the code and the content
# travel together. `GAME` must be the game the **launcher** built from this package
# (`ports/tools/gh-slice.sh (hosted) transfer_labels` supplies it, with `CTL`,
# `CONTROL_GAME` and `RES`); there is no `--dev-mod` any more.
#
# CONTROL=1 (the launcher run sets `CONTROL_GAME`) first launches the same Nightly
# **without** the package, where the item ids must be unknown.
#
# SELFTEST=1 flips Y's click-mode
# assertion first, then X's billboard
# assertion, then W's exact-retry
# assertion, then U's exact-plain assertion, then T's tag-scroll
# assertion, then S's tag-transfer
# assertion, R's grid-slot display
# assertion, R's water-entry assertion, Q's non-member fluid tag assertion, O's
# 40-entry assertion, N's non-matching-tag assertion and B's rate assertion (each
# must FAIL), proving the scenario can fail. INSERT_SELFTEST=1 flips I's direction
# assertion.
# CLEANUP_SELFTEST=1 flips L's cleanup assertion (it must FAIL too, asserting the
# stale label).
set -Eeuo pipefail
export LC_ALL=C
[ -z "${TL_DEBUG:-}" ] || set -x

CONTROL=${CONTROL:-0}
SELFTEST=${SELFTEST:-0}
INSERT_SELFTEST=${INSERT_SELFTEST:-0}
FLUID_SELFTEST=${FLUID_SELFTEST:-0}
CLEANUP_SELFTEST=${CLEANUP_SELFTEST:-0}

CLONE=${CLONE:-$(cd "$(dirname "$0")/../.." && pwd)}
# The port directory: in the campaign tree this script lives in ports/<id>/tools, and
# on the hosted runner the repository root IS the port root (tools/ beside
# horizon-mod.toml) — the directory above tools/ is both.
PORT=${PORT:-$(cd "$(dirname "$0")/.." && pwd)}
CTL=${CTL:-}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-/tmp/opencode/transfer_labels-e2e.sock}
KEEP=${KEEP:-0}
E2E_TMP=${E2E_TMP:-/tmp/opencode}
mkdir -p "$E2E_TMP" 2>/dev/null || true
WORLD=TransferLabelsE2E
CONTROL_WORLD=TransferLabelsControl
LABEL=transfer_labels:itemstack_extract_transfer_label
INSERT=transfer_labels:itemstack_insert_transfer_label
FLUID_EXTRACT=transfer_labels:fluidstack_extract_transfer_label
FLUID_INSERT=transfer_labels:fluidstack_insert_transfer_label
# Where the arena stands: the End's void, far from the central island.
X0=200
SX=$((X0 + 2))

command -v jq >/dev/null || { echo "missing jq (every assertion parses a ctl reply)" >&2; exit 1; }
[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

# The package this run is about: print its bytes and digest, so the log says which
# bytes were in the game and not just that something ran.
if [ -f "$PORT/transfer_labels.hmod" ]; then
    echo "package: $(stat -c%s "$PORT/transfer_labels.hmod") B sha256 $(sha256sum "$PORT/transfer_labels.hmod" | cut -d' ' -f1)"
fi
echo "manifest: $(grep -m1 '^version' "$PORT/horizon-mod.toml")"

SCRATCH=$(mktemp -d "$E2E_TMP/transfer_labels-home.XXXXXX")
# Where the visual-evidence frames land: the hosted workflow passes its own
# e2e-shots/ (exported as an artifact and read-open after the run), a local run
# keeps them in the scratch home.
SHOT_DIR=${SHOT_DIR:-$SCRATCH/shots}
mkdir -p "$SHOT_DIR" 2>/dev/null || true
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$XDG_CONFIG_HOME"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@" || { echo "FAIL: ctl $*" >&2; return 1; }; }
say() { ctl chat "/$1" >/dev/null; }
fail() { echo "FAIL: $*" >&2; ctl logs --lines 60 >&2 || true; exit 1; }
on_error() { echo "FAIL: line $1: '$2' exited $?" >&2; ctl logs --lines 40 >&2 || true; }
trap 'on_error "$LINENO" "$BASH_COMMAND"' ERR

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "$KEEP" = 1 ]; then
        echo "kept scratch: $SCRATCH" >&2
    else
        rm -rf "$SCRATCH" 2>/dev/null || true
    fi
    # The verdict summary and the exit status are the log's last lines: a FAIL
    # ends the script early and the game keeps logging after it, so the tool
    # that reads the tail (check-e2e-logs, check-slice) must find them here.
    if [ "$status" -eq 0 ]; then
        echo "PASS: the run completed"
    else
        echo "FAIL: the run exited $status"
    fi
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() { # launch [WORLD] [GAME]
    local world=${1:-$WORLD}
    local game=${2:-$GAME}
    rm -f "$SOCK"
    cd "$SCRATCH"
    # `--offscreen`, not `--headless`: the recipe phase opens a crafting-table menu
    # and clicks its slots, and a headless client never opens a screen (the same
    # reason pocketstorage and chisel launch offscreen for their craft phases).
    "$CTL" --socket "$SOCK" launch --game "$game" --world "$world" --seed 20261105 \
        --creative --offscreen --wait --resources "$RES" >/dev/null
    ctl wait-ready 120
    ctl wait 40
}

block_name() { ctl block "$1" "$2" "$3" | jq -r '.name // .block // empty'; }

# The End's void at X0: a stone floor and clear air above it. The player is
# teleported first, so the chunks the fills touch are loaded.
arena() {
    ctl command "execute in minecraft:the_end run tp @s $X0.5 104 0.5" >/dev/null
    local loaded=false
    for _ in $(seq 1 120); do
        ctl wait 5 >/dev/null
        if [ "$(ctl block "$X0" 100 0 | jq -r '.loaded // false')" = true ]; then
            loaded=true
            break
        fi
    done
    [ "$loaded" = true ] || fail "the End arena chunk never loaded"
    ctl command "execute in minecraft:the_end run fill $((X0 - 2)) 100 -26 $((X0 + 4)) 100 26 minecraft:stone" >/dev/null
    ctl wait 6 >/dev/null
    ctl command "execute in minecraft:the_end run fill $((X0 - 2)) 101 -26 $((X0 + 4)) 108 26 minecraft:air" >/dev/null
    ctl wait 6 >/dev/null
    ctl command "execute in minecraft:the_end run kill @e[type=!player]" >/dev/null
    ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
    ctl wait 20
    [ "$(block_name "$X0" 100 0)" = "minecraft:stone" ] || fail "the arena floor is not stone"
    [ "$(block_name "$X0" 101 0)" = "minecraft:air" ] || fail "the arena air above the floor is not air"
}

# Put a label item in the first hotbar slot and select it: `give` may fill a
# main-inventory slot that `select ITEM` cannot reach.
hold_label() { # hold_label [ITEM]
    local item=${1:-$LABEL} tries=0
    ctl command "item replace entity @s hotbar.0 with $item 3" >/dev/null
    ctl wait 4 >/dev/null
    ctl select 1 >/dev/null
    ctl wait 2 >/dev/null
    # The give's reply can lag behind its command under load, so the hand may
    # still be empty when the click comes (measured run 50235914730: the attach
    # at O never happened and the newest line stayed the give's). Wait until the
    # hand actually holds it.
    until ctl state | jq -e --arg i "$item" '.held.item == $i' >/dev/null 2>&1; do
        tries=$((tries + 1))
        [ "$tries" -lt 15 ] \
            || fail "the hand never held $item: $(ctl state | jq -c '{selected,held}')"
        ctl wait 2 >/dev/null
    done
}

# Stand where both faces of the column are reachable.
stand_at() { # stand_at Z
    ctl command "execute in minecraft:the_end run tp @s $(($SX - 2)).5 101 $1.5" >/dev/null
    ctl wait 6 >/dev/null
}

# A chest at y=101 (the labelled block) and one above it at y=102 (the target),
# with no label anywhere near them.
pair() { # pair Z
    local z=$1
    ctl command "execute in minecraft:the_end run fill $SX 101 $z $SX 102 $z minecraft:chest" >/dev/null
    ctl wait 6 >/dev/null
    [ "$(block_name "$SX" 101 "$z")" = "minecraft:chest" ] || fail "no chest at $SX,101,$z"
    [ "$(block_name "$SX" 102 "$z")" = "minecraft:chest" ] || fail "no chest at $SX,102,$z"
}

# The labelled block only; the target is placed after the label is on its face.
lower_chest() { # lower_chest Z
    ctl command "execute in minecraft:the_end run setblock $SX 101 $1 minecraft:chest" >/dev/null
    ctl wait 6 >/dev/null
    [ "$(block_name "$SX" 101 "$1")" = "minecraft:chest" ] || fail "no chest at $SX,101,$1"
}

# Attach a label to the top face of the chest at (SX, 101, Z), then build the
# target above it.
attach_top() { # attach_top Z
    local z=$1
    lower_chest "$z"
    stand_at "$z"
    hold_label
    ctl look-at-block "$SX" 101 "$z" up >/dev/null
    ctl wait 2 >/dev/null
    ctl interact "$SX" 101 "$z" up >/dev/null
    ctl wait 6 >/dev/null
    info "$SX" 101 "$z" up
    ctl command "execute in minecraft:the_end run setblock $SX 102 $z minecraft:chest" >/dev/null
    ctl wait 6 >/dev/null
}

# The newest chat line, waited for until it matches `pattern` (a case glob): a
# reply can lag behind its command in a freshly loaded or busy world, and matching
# an older line is worse than waiting. Fails after ~40 ticks, quoting the last line.
expect_message() { # expect_message PATTERN WHAT
    local pattern=$1 what=$2 reply="" i
    for i in $(seq 1 10); do
        reply=$(latest_message)
        case "$reply" in
            $pattern) echo "  $reply" >&2; return 0 ;;
        esac
        ctl wait 4 >/dev/null
    done
    fail "$what: '$reply'"
}

# The same wait, non-fatal: 0 when a newest line matched `pattern`, 1 after the
# tries. `wait_message PATTERN [TRIES]`.
wait_message() {
    local pattern=$1 tries=${2:-8} reply="" i
    for i in $(seq 1 "$tries"); do
        reply=$(latest_message)
        case "$reply" in
            $pattern) return 0 ;;
        esac
        ctl wait 4 >/dev/null
    done
    return 1
}

# The attach's reply, or the label's presence when the reply was lost, or one more
# click when the face is provably empty. The reply can be lost under load
# (measured run 50279108517: the newest line stayed the item give's and no attach
# reply ever arrived, although the hand held the label), and a second click on an
# occupied face would open the label menu instead of attaching - so every retry is
# guarded by a positive "No transfer label" read.
attach_click() { # attach_click Z ITEM
    local z=$1 item=$2 attempt
    if wait_message "Transfer label attached to the up face of $SX, 101, $z*" 8; then
        echo "  $(latest_message)" >&2
        return 0
    fi
    for attempt in 1 2 3; do
        say "transfer_labels info $SX 101 $z up"
        ctl wait 6 >/dev/null
        if ! ctl messages 6 | jq -r '.chat[]' | grep -q "No transfer label on the up face of $SX, 101, $z"; then
            # The face has a label: the lost line was the attach reply.
            echo "  the attach reply was lost; the label is on $SX,101,$z" >&2
            return 0
        fi
        ctl close >/dev/null 2>&1 || true
        hold_label "$item"
        ctl look-at-block "$SX" 101 "$z" up >/dev/null
        ctl wait 2 >/dev/null
        ctl interact "$SX" 101 "$z" up >/dev/null
        ctl wait 6 >/dev/null
        if wait_message "Transfer label attached to the up face of $SX, 101, $z*" 8; then
            echo "  $(latest_message)" >&2
            return 0
        fi
        echo "  attach attempt $attempt at $SX,101,$z did not land: $(ctl state 2>/dev/null | jq -c '{position, held, screen}' 2>/dev/null) crosshair=$(ctl looking-at 2>/dev/null | jq -c . 2>/dev/null)" >&2
    done
    fail "attaching to $SX,101,$z: no attach reply after $((attempt + 1)) clicks"
}

# Attach a label to the top face of the chest at (SX, 101, Z), then build the chest
# above it. `ITEM`/`FLOW` say which label; the line's own flow must match, so a label
# attached with the wrong item is caught here rather than in the behaviour below.
attach_top() { # attach_top Z [ITEM] [FLOW]
    local z=$1 item=${2:-$LABEL} flow=${3:-extract}
    lower_chest "$z"
    stand_at "$z"
    hold_label "$item"
    ctl look-at-block "$SX" 101 "$z" up >/dev/null
    ctl wait 2 >/dev/null
    ctl interact "$SX" 101 "$z" up >/dev/null
    ctl wait 6 >/dev/null
    # The attach's own reply, newest line only: an older info line must never
    # stand in for a click that attached nothing (measured, run 49855256986).
    attach_click "$z" "$item"
    info "$SX" 101 "$z" up
    [ "$FLOW" = "$flow" ] \
        || fail "the label on the top face reads flow=$FLOW, expected $flow"
    ctl command "execute in minecraft:the_end run setblock $SX 102 $z minecraft:chest" >/dev/null
    ctl wait 6 >/dev/null
    [ "$(block_name "$SX" 102 "$z")" = "minecraft:chest" ] || fail "no chest at $SX,102,$z"
}

# A cauldron's block id at (X, Y, Z): "minecraft:water_cauldron",
# "minecraft:lava_cauldron" or "minecraft:cauldron".
cauldron_block() { ctl block "$1" "$2" "$3" | jq -r '.block'; }

# Put a cauldron state at (X, Y, Z) and read it back.
set_cauldron() { # set_cauldron X Y Z BLOCK
    ctl setblock "$1" "$2" "$3" "$4" >/dev/null
    ctl wait 6 >/dev/null
    [ "$(cauldron_block "$1" "$2" "$3")" = "${4%%[*}" ] \
        || fail "no $4 at $1,$2,$3: $(ctl block "$1" "$2" "$3")"
}

# A label on the top face of the cauldron at (SX, 101, Z), then the cauldron across
# that face at (SX, 102, Z) (a covered face cannot be clicked in this slice).
attach_cauldron_top() { # attach_cauldron_top Z LOWER_BLOCK UPPER_BLOCK ITEM FLOW
    local z=$1 lower=$2 upper=$3 item=${4:-$FLUID_EXTRACT} flow=${5:-fluid_extract}
    set_cauldron "$SX" 101 "$z" "$lower"
    stand_at "$z"
    hold_label "$item"
    ctl look-at-block "$SX" 101 "$z" up >/dev/null
    ctl wait 2 >/dev/null
    ctl interact "$SX" 101 "$z" up >/dev/null
    ctl wait 6 >/dev/null
    attach_click "$z" "$item"
    info "$SX" 101 "$z" up
    [ "$FLOW" = "$flow" ] \
        || fail "the label on the top face reads flow=$FLOW, expected $flow"
    set_cauldron "$SX" 102 "$z" "$upper"
}

# Open the label menu at Z (its labelled face must be bare: call it before the
# block across the face is placed), click BUCKET into filter slot 0, and put the
# bucket back. A fluid grid's click is a ghost one (`FluidFilter.setFilter`):
# the entry names the fluid and the cursor keeps the bucket.
filter_slot() { # the menu's filter slot 0 as the open screen draws it
    ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].item // "empty"'
}

menu_click_bucket() { # menu_click_bucket Z BUCKET EXPECTED_DISPLAY [SHOT] [INVERT]
    local z=$1 bucket=$2 expected=$3
    local shot=${4:-fluid-filter-selftest$SELFTEST.png} invert=${5:-$SELFTEST} shown
    ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
    ctl wait 4 >/dev/null
    ctl select transfer_labels:label_accessor >/dev/null
    ctl wait 2 >/dev/null
    ctl look-at-block "$SX" 101 "$z" up >/dev/null
    ctl interact "$SX" 101 "$z" up >/dev/null
    ctl wait-for screen container --timeout 10 >/dev/null \
        || fail "the accessor did not open the label menu at $z"
    ctl wait 4 >/dev/null
    ctl command "item replace entity @s hotbar.1 with $bucket 1" >/dev/null
    ctl wait 4 >/dev/null
    ctl click-slot 1 >/dev/null
    ctl wait 4 >/dev/null
    ctl click-slot 300 >/dev/null
    ctl wait 4 >/dev/null
    # The entry names the fluid; the grid slot must draw the bucket that holds
    # it (a fluid is not an item, so the fluid's own name draws nothing).
    shown=$(filter_slot)
    if [ "$invert" = 1 ]; then
        echo "(selftest, must fail) asserting the fluid entry's grid slot is empty"
        [ "$shown" = empty ] \
            || fail "fluid display selftest: the grid slot shows $shown, expected the wrong state"
    fi
    [ "$shown" = "$expected" ] \
        || fail "the fluid entry's grid slot shows '$shown', expected '$expected'"
    echo "  the entry's grid slot shows $shown"
    ctl screenshot "$SHOT_DIR/$shot" >/dev/null
    # An empty-cursor click clears the entry; the slot must empty with it.
    ctl click-slot 1 >/dev/null
    ctl wait 4 >/dev/null
    ctl click-slot 300 >/dev/null
    ctl wait 4 >/dev/null
    shown=$(filter_slot)
    [ "$shown" = empty ] || fail "the cleared fluid entry still shows '$shown' in the grid"
    echo "  after clearing: the grid slot is empty"
    # The frame after the clear is the differential of the fluid drawing: the
    # same screen and slot, with nothing drawn there.
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/${shot%.png}-cleared.png" >/dev/null
    echo "  cleared frame: ${shot%.png}-cleared.png sha256 $(sha256sum "$SHOT_DIR/${shot%.png}-cleared.png" | cut -d' ' -f1)"
    # Set it again for the transfer differential that follows.
    ctl click-slot 1 >/dev/null
    ctl wait 4 >/dev/null
    ctl click-slot 300 >/dev/null
    ctl wait 4 >/dev/null
    ctl click-slot 1 >/dev/null
    ctl wait 4 >/dev/null
    ctl close >/dev/null
    ctl wait 6 >/dev/null
}


# Fill a container at a given height: the plain pair fills y=101, the insert cases
# fill the upper chest at y=102 (which is their source).
fill_at() { # fill_at Y Z ITEM COUNT
    ctl container "$SX" "$1" "$2" "$3" "$4" >/dev/null
    ctl wait 4 >/dev/null
}

fill_source() { # fill_source Z ITEM COUNT
    fill_at 101 "$1" "$2" "$3"
}

carried_labels() {
    ctl inventory | jq '[.hotbar[], .main[] | select(.item == "'"$LABEL"'") | .count] | add // 0'
}

count_in() { # count_in Y Z ITEM
    ctl container "$SX" "$1" "$2" \
        | jq --arg item "$3" '[.slots[] | select(.item == $item) | .count] | add // 0'
}

# Two container reads are not atomic: with one item moving every 20 ticks an
# activation can land between them, so the pair shows the item in neither container
# (it is in the destination by the time the second read runs). Read the sink, the
# source, then the sink again and only trust the pair when the two sink reads agree
# — then no activation happened inside the window and the total is exact.
# Echoes "sink source".
stable_pair() { # stable_pair SINK_Y SOURCE_Y Z ITEM
    local sink source again tries=0
    while [ "$tries" -lt 30 ]; do
        tries=$((tries + 1))
        sink=$(count_in "$1" "$3" "$4")
        source=$(count_in "$2" "$3" "$4")
        again=$(count_in "$1" "$3" "$4")
        if [ "$sink" = "$again" ]; then
            echo "$sink $source"
            return 0
        fi
        ctl wait 2 >/dev/null
    done
    return 1
}

# `/transfer_labels info X Y Z FACE`: the line, then its fields in FACE, MODE,
# TYPE, AMOUNT, SPEED, INTERVAL, PER_OP, ENTRIES, TICKS and ok.
info() { # info X Y Z FACE
    say "transfer_labels info $1 $2 $3 $4"
    # The reply can lag under load (a relaunched world renders while it ticks):
    # read again instead of failing on the first empty read. `ctl messages` is
    # newest first, so the first match is the reply just sent - and it must be
    # this label's line: an older position's line (a previous phase's) matched
    # first when the fresh reply lagged (measured, run 50492293019 at X).
    INFO_LINE=""
    for _ in $(seq 1 10); do
        ctl wait 6 >/dev/null
        INFO_LINE=$(ctl messages 40 | jq -r '.chat[]' | grep -m1 "label $4 at $1,$2,$3 " || true)
        [ -n "$INFO_LINE" ] && break
    done
    [ -n "$INFO_LINE" ] || fail "no /transfer_labels info reply for $1,$2,$3 $4"
    eval "$(python3 "$PORT/tools/parse_info.py" "$INFO_LINE")"
    [ "${ok:-0}" = 1 ] || fail "the info line did not parse: $INFO_LINE"
    echo "  $INFO_LINE" >&2
}

# A rate window must not end on the label's own tick boundary: the command runs
# before the level tick, so an `info` read at a game time that is a multiple of 20
# can be taken *before* that tick's activation and the count misses it, while
# floor(T1/20) - floor(T0/20) counts it (measured: dest 12 at ticks=1880 with 13
# activations due). Read until both ends sit off the boundary, then the formula is
# exact and a real skipped activation still fails.
read_off_boundary() { # read_off_boundary X Y Z FACE
    local tries=0
    info "$1" "$2" "$3" "$4"
    while [ "$((TICKS % 20))" = 0 ] && [ "$tries" -lt 5 ]; do
        tries=$((tries + 1))
        ctl wait 3 >/dev/null
        info "$1" "$2" "$3" "$4"
    done
}

label_cmd() { # label_cmd ARGS...
    say "transfer_labels $*"
    ctl wait 8 >/dev/null
    ctl messages 4 | jq -r '.chat[]' | head -2 | sed 's/^/  | /' >&2
}

expect_no_label() { # expect_no_label X Y Z FACE
    say "transfer_labels info $1 $2 $3 $4"
    expect_message "No transfer label on the*" "a label is still on the $4 face of $1,$2,$3"
}

# The control: the same Nightly, unmodified (the launcher exports it as
# `CONTROL_GAME`), so the only difference is the package. The item id must be unknown.
control_leg() {
    echo "== control: the same Nightly without this package =="
    launch "$CONTROL_WORLD" "$CONTROL_GAME"
    arena
    ctl command "item replace entity @s hotbar.0 with $LABEL 1" >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "'"$LABEL"'")] | length == 0' >/dev/null \
        || fail "the control game has the label item, so the package was in it"
    ctl command "execute in minecraft:the_end run setblock $SX 101 0 $LABEL" >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    local name
    name=$(block_name "$SX" 101 0)
    [ "$name" = "minecraft:air" ] || fail "the control game holds $name, so the item id was known"
    echo "  without the package: no label item, the block stayed $name"
    ctl quit >/dev/null 2>&1 || true
}

echo "== launch (The End arena, content + native bundle) =="
if [ "$CONTROL" = 1 ]; then
    [ -n "$CONTROL_GAME" ] || { echo "CONTROL=1 needs CONTROL_GAME" >&2; exit 2; }
    control_leg
fi
launch
arena

ctl command "item replace entity @s hotbar.0 with $LABEL 1" >/dev/null
ctl wait 4 >/dev/null
ctl inventory | jq -e '[.hotbar[], .main[] | select(.item == "'"$LABEL"'")] | length >= 1' >/dev/null \
    || fail "the label item did not register: $(ctl inventory | jq -c '{hotbar,main}')"

# The newest chat line: an assertion about one reply must not match an older one
# (the attach phases print info lines for the same positions).
latest_message() { ctl messages 1 | jq -r '.chat[0] // empty'; }

echo "== L: a label dies with its block, and a state change keeps it =="
# A label is stuck to a block: when that block is broken or replaced the label
# must come off, or it keeps ticking a block that is no longer there. A label
# one column away is the differential (only the changed block's labels go), and
# a state-only change of the same block must keep its label (a chest turned to
# face another way is the same chest).
attach_top 2
attach_top 4
ctl command "execute in minecraft:the_end run setblock $SX 101 2 minecraft:air" >/dev/null
ctl wait 10 >/dev/null
if [ "$CLEANUP_SELFTEST" = 1 ]; then
    echo "(cleanup selftest: asserting the stale label is still there)"
    say "transfer_labels info $SX 101 2 up"
    expect_message "label* at *" "cleanup selftest: the reply was not the stale label"
else
    expect_no_label "$SX" 101 2 up
fi
info "$SX" 101 4 up
[ "$ok" = 1 ] || fail "the neighbouring label did not survive its neighbour's block being broken"
ctl command "execute in minecraft:the_end run setblock $SX 101 4 minecraft:chest[facing=east]" >/dev/null
ctl wait 10 >/dev/null
info "$SX" 101 4 up
[ "$ok" = 1 ] || fail "a same-block state change removed the label"
ctl command "execute in minecraft:the_end run setblock $SX 101 4 minecraft:stone" >/dev/null
ctl wait 10 >/dev/null
expect_no_label "$SX" 101 4 up
echo "  the broken block's label is gone, the neighbour's survived a break beside it and a state change on itself, and a replaced block lost its label"

echo "== A: a full chest under an empty one, with no label, moves nothing =="
pair -18
fill_source -18 minecraft:cobblestone 64
[ "$(count_in 101 -18 minecraft:cobblestone)" = 64 ] || fail "the source chest did not take 64 cobblestone"
ctl wait 40 >/dev/null
[ "$(count_in 102 -18 minecraft:cobblestone)" = 0 ] \
    || fail "a chest with no label transferred items: $(ctl container "$SX" 102 -18 | jq -c .)"
echo "  no label: the target holds 0, the source 64"

echo "== Y: clone, pickup-all and the quick-craft drag in the label's menu =="
# The three click modes vanilla handles beside the plain pickup: a middle
# click clones a slot's stack onto the cursor in creative, a double click
# gathers matching stacks into it, and a drag spreads it over the slots it
# crosses. The port's menu is the mod's own, so these rules live in
# runtime.rs; this leg drives them through the real screen. SELFTEST=1
# asserts the gathered stack stayed off the cursor (must FAIL).
YZ=-22
lower_chest "$YZ"
stand_at "$YZ"
hold_label
ctl look-at-block "$SX" 101 "$YZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$YZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$YZ" "$LABEL"
info "$SX" 101 "$YZ" up
[ "$ok" = 1 ] || fail "the label for the click-mode phase was not attached"
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$YZ" up >/dev/null
ctl interact "$SX" 101 "$YZ" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the accessor did not open the label menu at $YZ"
ctl wait 4 >/dev/null

# A menu slot as the open screen draws it, by its menu slot number.
grid_count() { ctl screen | jq -r --argjson s "$1" '[.slots[] | select(.slot == $s)][0].count // 0'; }
# The same read, waited for: a screen can lag a click it already took.
grid_wait() { # grid_wait MENU_SLOT EXPECTED
    local i
    for i in 1 2 3 4 5 6 7 8; do
        [ "$(grid_count "$1")" = "$2" ] && return 0
        ctl wait 2 >/dev/null
    done
    return 1
}
stone_state() { # the cursor, the two filter slots and the inventory's stone
    echo "cursor=$(ctl inventory | jq -r '.carried.count // 0') slot0=$(grid_count 300) slot1=$(grid_count 301) inventory-stone=$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "minecraft:stone") | .count] | add // 0')"
}
# Four stone into a filter slot through the cursor.
entry_put() { # entry_put MENU_SLOT
    ctl command "item replace entity @s hotbar.1 with minecraft:stone 4" >/dev/null
    ctl wait 4 >/dev/null
    echo "  put $1: before the pickup $(stone_state)" >&2
    ctl click-slot 1 >/dev/null
    ctl wait 2 >/dev/null
    echo "  put $1: after the pickup $(stone_state)" >&2
    ctl click-slot "$1" >/dev/null
    ctl wait 4 >/dev/null
    echo "  put $1: after the place $(stone_state)" >&2
}
entry_put 300
entry_put 301
[ "$(grid_count 300)" = 4 ] || fail "filter slot 0 holds $(grid_count 300), expected 4"
[ "$(grid_count 301)" = 4 ] || fail "filter slot 1 holds $(grid_count 301), expected 4"

# The first click takes slot 0's four; the second press lands within vanilla's
# 250 ms double-click window and is PICKUP_ALL, gathering slot 1's four too.
# `drag-at` with one point is a real mouse press and release (a `click` on a
# slot is the station's direct click and never sets the double-click chain),
# and nothing may run between the two presses: a ctl round trip apart they are
# two clicks, not a double click.
SLOT_XY=$(ctl ui | jq -r '[.widgets[] | select(.id == "slot-300")][0].bounds | "\(((.[0] + 8) | round)) \(((.[1] + 8) | round))"')

# The client half: the mod's own widget is drawn on the stock chest screen and
# the wheel over a filter slot steps that entry through /transfer_labels step.
# SELFTEST=1 asserts the wheel did not step it (must FAIL).
entry_count() { # entry_count SLOT: the entry's number in the newest info line
    sed -n "s/.*\[slot$1=[^,]*,\([0-9][0-9]*\).*/\1/p" <<<"$INFO_LINE" | head -1
}
STEP_WIDGET=$(ctl ui | jq -r '[.widgets[] | select((.label // "") | startswith("Wheel step:"))][0].label // "none"')
[ "$STEP_WIDGET" = "Wheel step: x1" ] \
    || fail "the mod's step button reads '$STEP_WIDGET', expected Wheel step: x1"
echo "  the mod's own widget: $STEP_WIDGET"
info "$SX" 101 "$YZ" up
WHEEL_BEFORE=$(entry_count 0)
[ -n "$WHEEL_BEFORE" ] || fail "filter slot 0 names no entry to step"
ctl scroll-at $SLOT_XY 1 >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$YZ" up
WHEEL_AFTER=$(entry_count 0)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the wheel did not step the entry"
    [ "$WHEEL_AFTER" = "$WHEEL_BEFORE" ] \
        || fail "wheel selftest: the entry is $WHEEL_AFTER, expected the wrong state"
else
    [ "$WHEEL_AFTER" = "$((WHEEL_BEFORE + 1))" ] \
        || fail "the wheel stepped the entry to $WHEEL_AFTER, expected $((WHEEL_BEFORE + 1))"
    echo "  wheel up over slot 0: the entry stepped $WHEEL_BEFORE -> $WHEEL_AFTER"
    ctl scroll-at $SLOT_XY -1 >/dev/null
    ctl wait 6 >/dev/null
    info "$SX" 101 "$YZ" up
    [ "$(entry_count 0)" = "$WHEEL_BEFORE" ] \
        || fail "the wheel down did not put the entry back to $WHEEL_BEFORE"
    echo "  wheel down: back to $WHEEL_BEFORE"
fi
GAP=""
for ATTEMPT in 1 2 3 4 5; do
    # Reset: park whatever the cursor holds in filter slot 19 and clear it,
    # then set the two four-entries by command.
    label_cmd clear "$SX" 101 "$YZ" up 19
    ctl click-slot 319 >/dev/null
    ctl wait 2 >/dev/null
    label_cmd clear "$SX" 101 "$YZ" up 19
    label_cmd clear "$SX" 101 "$YZ" up 0
    label_cmd clear "$SX" 101 "$YZ" up 1
    label_cmd entry "$SX" 101 "$YZ" up 0 minecraft:stone 4
    label_cmd entry "$SX" 101 "$YZ" up 1 minecraft:stone 4
    T0=$(date +%s%3N)
    ctl drag-at $SLOT_XY >/dev/null
    ctl drag-at $SLOT_XY >/dev/null
    T1=$(date +%s%3N)
    GAP=$((T1 - T0))
    echo "  double-click attempt $ATTEMPT: the two presses took at most $GAP ms"
    [ "$(grid_count 301)" = 0 ] && break
done
# The cursor's own reply lags a click behind, so the gather is read by where it
# went: slot 1 must be empty, and a click back into slot 0 deposits all eight.
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the gathered slot kept its stack"
    [ "$(grid_count 301)" = 4 ] \
        || fail "click-mode selftest: the gather emptied slot 1, expected the wrong state"
else
    grid_wait 301 0 \
        || fail "the double click gathered nothing: slot 1 still holds $(grid_count 301) after 5 attempts, each two presses $GAP ms apart at most"
    # The cursor's own reply lags a click behind, and a deposit click raced it
    # twice (runs 50494031042, 50496843335). Read by conservation instead:
    # closing the menu returns the cursor to the inventory, which must then
    # hold all eight.
    [ "$(grid_count 301)" = 0 ] || fail "slot 1 refilled before the gather read: $(grid_count 301)"
    ctl close >/dev/null 2>&1 || true
    ctl wait 6 >/dev/null
    GATHERED=$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "minecraft:stone") | .count] | add // 0')
    [ "$GATHERED" = 8 ] \
        || fail "the double click gathered $GATHERED into the inventory, expected 8"
    echo "  pick-all: a double click gathered 8 stone (slot 1 emptied, the 8 back in the inventory)"
    # Reopen the menu for the click-mode probes.
    ctl look-at-block "$SX" 101 "$YZ" up >/dev/null
    ctl wait 2 >/dev/null
    ctl interact "$SX" 101 "$YZ" up >/dev/null
    ctl wait-for screen container --timeout 10 >/dev/null \
        || fail "the label menu did not reopen at $YZ"
    ctl wait 4 >/dev/null

    # The cursor has to be empty before a drag or a middle click: a carried
    # stack turns the middle press into a clone drag (its release a plain
    # click) and the drag's own count into the wrong budget (slice 20's
    # measurement). Park whatever it holds in filter slot 19, then clear it.
    park_cursor() {
        label_cmd clear "$SX" 101 "$YZ" up 19
        ctl click-slot 319 >/dev/null
        ctl wait 2 >/dev/null
        label_cmd clear "$SX" 101 "$YZ" up 19
    }
    # The GUI centres of the named menu slots, as drag-at points.
    slot_points() { # slot_points MENU_SLOT...
        local want="[]" s
        for s in "$@"; do want=$(jq -c ". + [\"slot-$s\"]" <<<"$want"); done
        ctl ui | jq -r --argjson want "$want" \
            '[.widgets[] | select(.id as $i | $want | index($i))] | sort_by(.id) | map(.bounds | "\(((.[0] + 8) | round)) \(((.[1] + 8) | round))") | join(" ")'
    }

    # Drag variants, recorded not asserted: the collection is the screen's,
    # and this run measures which of its conditions refuses the second slot
    # (a near vs a far grid slot, and a press on the player's inventory whose
    # slot maps in every model). Each variant starts from an empty cursor and
    # an empty grid, prints the entries the mod received and the counts the
    # menu shows.
    drag_probe() { # drag_probe NAME COUNT FROM TO...
        local name=$1 count=$2 from=$3 s
        shift 3
        for s in 2 3 4 5; do label_cmd clear "$SX" 101 "$YZ" up $s; done
        park_cursor
        ctl command "item replace entity @s hotbar.1 with minecraft:stone $count" >/dev/null
        ctl wait 4 >/dev/null
        ctl click-slot 1 >/dev/null
        ctl wait 4 >/dev/null
        ctl drag-at $(slot_points "$from" "$@") >/dev/null
        ctl wait 6 >/dev/null
        info "$SX" 101 "$YZ" up
        ctl wait 10 >/dev/null
        echo "  drag $name: grid $(grid_count 302)/$(grid_count 303)/$(grid_count 304) inv10=$(grid_count 10) carried=$(ctl menu | jq -r '.carried.count // 0')"
    }

    echo "  slot bounds: $(ctl ui | jq -c '[.widgets[] | select(.id == "slot-302" or .id == "slot-303" or .id == "slot-320" or .id == "slot-10") | {id, bounds}]')"
    drag_probe six-near 6 302 303
    drag_probe six-far 6 302 320
    drag_probe six-from-inventory 6 10 302

    # A middle click clones in creative (the pin's CLONE arm): the slot keeps
    # its stack, the cursor gets a full one, read back by depositing it.
    for s in 2 3 4; do label_cmd clear "$SX" 101 "$YZ" up $s; done
    park_cursor
    label_cmd clear "$SX" 101 "$YZ" up 0
    label_cmd entry "$SX" 101 "$YZ" up 0 minecraft:stone 8
    ctl wait 4 >/dev/null
    # The slot's sync can lag the command that set it (a probe read 0 while the
    # middle click below cloned 64): wait for the slot itself, not a fixed few ticks.
    grid_wait 300 8 || fail "the clone probe's entry never reached its slot (slot0=$(grid_count 300))"
    echo "  clone probe: slot0=$(grid_count 300) carried=$(ctl menu | jq -r '.carried.count // 0')"
    ctl click slot-300 middle >/dev/null
    ctl wait 4 >/dev/null
    echo "  clone probe after the middle click: slot0=$(grid_count 300) carried=$(ctl menu | jq -r '.carried.count // 0')"
    ctl click-slot 305 >/dev/null
    ctl wait 4 >/dev/null
    CLONE_SLOT=$(grid_count 300)
    CLONE_DEPOSIT=$(grid_count 305)
    echo "  clone probe after the deposit: slot0=$CLONE_SLOT slot5=$CLONE_DEPOSIT"

    if [ "$SELFTEST" != 1 ]; then
        [ "$CLONE_DEPOSIT" = 64 ] && [ "$CLONE_SLOT" = 8 ] \
            || fail "the middle click left $CLONE_DEPOSIT in an empty slot and $CLONE_SLOT in slot 0, expected a clone of 64 keeping 8"
        echo "  clone: a middle click put 64 in an empty slot, the slot kept its 8"
    fi
fi
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null

echo "== X: the label's billboard is drawn on its face =="
# Upstream draws the label's own texture as a flat 1x1 quad on the face it
# covers, just off it and full bright (LabelClientEvents.onRender). At this pin
# the drawing route is submit_custom_geometry with a standalone model; the four
# render hooks the brief named cannot draw a non-block (notes.md records the
# gate). The player stands two blocks west of a bare chest and looks at its west
# face; the frame with the label and the frame after its removal are compared in
# the right half of the upper picture, and two unlabelled frames are the
# still-picture control. SELFTEST=1 asserts the billboard is absent (must FAIL).
XZ=8
ctl command "execute in minecraft:the_end run setblock $SX 101 $XZ minecraft:chest" >/dev/null
ctl wait 6 >/dev/null
stand_at "$XZ"
hold_label
ctl look-at-block "$SX" 101 "$XZ" west >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$XZ" west >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$XZ" west
[ "$X" = "$SX" ] && [ "$Y" = 101 ] && [ "$Z" = "$XZ" ] && [ "$FACE" = west ] \
    || fail "the label reads $FACE at $X,$Y,$Z, expected west at $SX,101,$XZ"
ctl wait 10 >/dev/null
ctl screenshot "$SHOT_DIR/billboard-with-selftest$SELFTEST.png" >/dev/null
label_cmd remove "$SX" 101 "$XZ" west
ctl wait 10 >/dev/null
expect_no_label "$SX" 101 "$XZ" west
ctl screenshot "$SHOT_DIR/billboard-without-selftest$SELFTEST.png" >/dev/null
ctl wait 20 >/dev/null
ctl screenshot "$SHOT_DIR/billboard-control-selftest$SELFTEST.png" >/dev/null
# The differing pixels in the crop (fractions of the picture): the labelled
# frame against the unlabelled one, and two unlabelled frames against each other.
shot_diff() { # shot_diff A B
    python3 "$PORT/tools/png_diff.py" "$SHOT_DIR/$1" "$SHOT_DIR/$2" \
        --left 0.5 --top 0.1 --right 1.0 --bottom 0.5 \
        | sed -n 's/^diff=\([0-9][0-9]*\).*/\1/p'
}
WITH=$(shot_diff "billboard-with-selftest$SELFTEST.png" "billboard-without-selftest$SELFTEST.png")
STILL=$(shot_diff "billboard-without-selftest$SELFTEST.png" "billboard-control-selftest$SELFTEST.png")
[ -n "$WITH" ] && [ -n "$STILL" ] || fail "the screenshot comparison printed no diff"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the billboard is not drawn"
    [ "$WITH" -lt 500 ] \
        || fail "billboard selftest: the labelled and unlabelled frames differ in $WITH pixels, expected the wrong state"
else
    [ "$WITH" -ge 500 ] \
        || fail "the label's billboard is not drawn: only $WITH pixels differ between a labelled and an unlabelled face"
    [ "$STILL" -le 100 ] \
        || fail "two unlabelled frames differ in $STILL pixels: the picture moves on its own"
    echo "  the billboard covers $WITH pixels; two unlabelled frames agree ($STILL)"
fi

echo "== W: a refused exact insert falls through to a later source slot =="
# Upstream's transferItems keeps walking the source's slots after the
# destination refuses an exact insert (`continue`); only the multi-slot gather
# is all-or-nothing. The destination has no room for stone but 20 for dirt:
# source slot 0 holds 32 stone (entry 32) - refused; slot 1 holds 16 dirt
# (entry 16) - it fits. A port that ends the activation at the first refusal
# moves nothing. SELFTEST=1 asserts the activation ended there (must FAIL).
WZ=16
attach_top "$WZ"
label_cmd filter "$SX" 101 "$WZ" up whitelist
label_cmd type "$SX" 101 "$WZ" up exact_count
label_cmd speed "$SX" 101 "$WZ" up 38
label_cmd amount "$SX" 101 "$WZ" up 63
label_cmd entry "$SX" 101 "$WZ" up 0 minecraft:stone 32
label_cmd entry "$SX" 101 "$WZ" up 1 minecraft:dirt 16
for SLOT in $(seq 0 25); do
    ctl command "item replace block $SX 102 $WZ container.$SLOT with minecraft:stone 64" >/dev/null
done
ctl command "item replace block $SX 102 $WZ container.26 with minecraft:dirt 44" >/dev/null
ctl wait 6 >/dev/null
[ "$(count_in 102 "$WZ" minecraft:dirt)" = 44 ] || fail "the destination does not hold 44 dirt (20 free for it)"
ctl command "item replace block $SX 101 $WZ container.0 with minecraft:stone 32" >/dev/null
ctl command "item replace block $SX 101 $WZ container.1 with minecraft:dirt 16" >/dev/null
ctl wait 25 >/dev/null
W_DIRT=$(count_in 102 "$WZ" minecraft:dirt)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the refused exact insert ended the activation"
    [ "$W_DIRT" = 44 ] \
        || fail "exact retry selftest: the destination dirt is $W_DIRT, expected the wrong state"
else
    [ "$W_DIRT" = 60 ] \
        || fail "the later slot's exact 16 did not move (destination dirt $W_DIRT), expected the retry"
    [ "$(count_in 101 "$WZ" minecraft:stone)" = 32 ] || fail "the 32 stone moved, expected it to stay"
    [ "$(count_in 101 "$WZ" minecraft:dirt)" = 0 ] || fail "the dirt did not move whole"
    echo "  the refused 32 fell through: 16 dirt moved, the 32 stone stayed"
fi

echo "== U: an exact entry made from a plain stack names that exact stack =="
# A menu-made entry keeps the stack's component token, the empty patch
# included: the exact gather then counts only plain stacks. The source holds
# one named stack and nothing plain, so a plain entry moves nothing - an
# id-only gather would take the named one. The command-made entry afterwards
# is the differential: no token, the item rule, the named stack moves.
# SELFTEST=1 asserts the named stack moved (must FAIL).
UZ=-2
lower_chest "$UZ"
stand_at "$UZ"
hold_label
ctl look-at-block "$SX" 101 "$UZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$UZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$UZ" "$LABEL"
info "$SX" 101 "$UZ" up
[ "$FLOW" = extract ] || fail "the label on the top face reads flow=$FLOW, expected extract"
label_cmd filter "$SX" 101 "$UZ" up whitelist
label_cmd speed "$SX" 101 "$UZ" up 38
label_cmd amount "$SX" 101 "$UZ" up 63
label_cmd type "$SX" 101 "$UZ" up exact_count
# The plain 16-stack goes into filter slot 0 through the menu: the only path
# that writes a stack's token into an entry.
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$UZ" up >/dev/null
ctl interact "$SX" 101 "$UZ" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the accessor did not open the label menu at $UZ"
ctl wait 4 >/dev/null
ctl command "item replace entity @s hotbar.1 with minecraft:stone 16" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$UZ" up
[ "$ENTRIES" = 1 ] || fail "the filter has $ENTRIES entries, expected 1"
ctl command "execute in minecraft:the_end run setblock $SX 102 $UZ minecraft:chest" >/dev/null
ctl wait 6 >/dev/null
ctl command "item replace block $SX 101 $UZ container.0 with minecraft:stone[custom_data={marker:1}] 16" >/dev/null
ctl wait 25 >/dev/null
U_DEST=$(count_in 102 "$UZ" minecraft:stone)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the named stone moved for a plain entry"
    [ "$U_DEST" -gt 0 ] \
        || fail "component exact selftest: nothing moved, expected the wrong state"
else
    [ "$U_DEST" = 0 ] \
        || fail "the plain entry moved $U_DEST named items, expected none"
    [ "$(count_in 101 "$UZ" minecraft:stone)" = 16 ] \
        || fail "the source lost the named stack to a plain entry"
    echo "  plain entry: nothing moved, the named 16 stayed"
fi
# The differential: a command-made entry carries no token and keeps the item
# rule, so it takes the named stack.
label_cmd clear "$SX" 101 "$UZ" up 0
label_cmd entry "$SX" 101 "$UZ" up 0 minecraft:stone 16
ctl wait 25 >/dev/null
U_BOTH=$(count_in 102 "$UZ" minecraft:stone)
[ "$U_BOTH" = 16 ] || fail "a tokenless entry moved $U_BOTH, expected the named 16"
echo "  command entry: the named 16 moved"

echo "== V: a regulating entry counts only the stack it names =="
# The destination holds 16 plain stone while the entry wants 20 of a named
# stack: an id-wide count reads 16 already there and moves 4 more, the exact
# count reads none and fills the twenty. VZ is a fresh column.
VZ=14
lower_chest "$VZ"
stand_at "$VZ"
hold_label
ctl look-at-block "$SX" 101 "$VZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$VZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$VZ" "$LABEL"
info "$SX" 101 "$VZ" up
[ "$FLOW" = extract ] || fail "the label on the top face reads flow=$FLOW, expected extract"
label_cmd filter "$SX" 101 "$VZ" up whitelist
label_cmd speed "$SX" 101 "$VZ" up 38
label_cmd amount "$SX" 101 "$VZ" up 63
label_cmd type "$SX" 101 "$VZ" up regulating
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$VZ" up >/dev/null
ctl interact "$SX" 101 "$VZ" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the accessor did not open the label menu at $VZ"
ctl wait 4 >/dev/null
ctl command "item replace entity @s hotbar.1 with minecraft:stone[custom_data={marker:1}] 20" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$VZ" up
[ "$ENTRIES" = 1 ] || fail "the filter has $ENTRIES entries, expected 1"
ctl command "execute in minecraft:the_end run setblock $SX 102 $VZ minecraft:chest" >/dev/null
ctl wait 6 >/dev/null
# The destination first, the source second: a matching label activates between
# two setup commands otherwise (the slice-14 harness fact).
ctl command "item replace block $SX 102 $VZ container.0 with minecraft:stone 16" >/dev/null
ctl command "item replace block $SX 101 $VZ container.0 with minecraft:stone[custom_data={marker:1}] 64" >/dev/null
ctl wait 45 >/dev/null
V_DEST=$(count_in 102 "$VZ" minecraft:stone)
[ "$V_DEST" = 36 ] \
    || fail "the regulating entry left $V_DEST on the destination, expected 36 (16 plain + the 20 named)"
echo "  regulating: the destination holds 36 (the 16 plain + 20 named), not 20"

echo "== T: an item put in the grid under the tag kind keeps one of its own tags =="
# Upstream's `TagFilterExtra.initTag` keeps one of the tags of the stack put
# in a filter slot, and the tag kind then matches that tag's members; a
# kind-button click scrolls that tag to the next one of the item's list
# (`nextTag`). Here an oak log clicked into the menu grid must carry one of its
# tags (shown beside the entry), the click must scroll it, and the label must
# move the members of the scrolled tag while a member of the first tag only
# (an oak leaf) stays. The across-the-face chest is placed after the menu
# session: a covered face cannot be clicked.
TZ=-20
lower_chest "$TZ"
stand_at "$TZ"
hold_label
ctl look-at-block "$SX" 101 "$TZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$TZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$TZ" "$LABEL"
info "$SX" 101 "$TZ" up
[ "$ok" = 1 ] || fail "the label for the item-tag phase was not attached"
label_cmd filter "$SX" 101 "$TZ" up whitelist
label_cmd type "$SX" 101 "$TZ" up tag
label_cmd amount "$SX" 101 "$TZ" up 63
label_cmd speed "$SX" 101 "$TZ" up 38
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$TZ" up >/dev/null
ctl interact "$SX" 101 "$TZ" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the accessor did not open the label menu at $TZ"
ctl wait 4 >/dev/null
ctl command "item replace entity @s hotbar.1 with minecraft:oak_log 1" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$TZ" up
case "$INFO_LINE" in
    *"slot0=minecraft:oak_log,1@"*) ;;
    *) fail "the oak-log entry carries no tag: $INFO_LINE" ;;
esac
TAG=${INFO_LINE#*@}
TAG=${TAG%%]*}
echo "  the entry carries one of the item's tags: $TAG"
# The kind button scrolls the entry's tag to the next tag of the item's own
# list (`TagFilterExtra.nextTag`): the accessor is still in hand, so the menu
# reopens on the same face.
ctl look-at-block "$SX" 101 "$TZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$TZ" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null \
    || fail "the accessor did not reopen the label menu at $TZ"
ctl wait 4 >/dev/null
ctl click-slot 321 >/dev/null
ctl wait 4 >/dev/null
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$TZ" up
TAG2=${INFO_LINE#*@}
TAG2=${TAG2%%]*}
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the tag did not change"
    [ "$TAG2" = "$TAG" ] \
        || fail "tag scroll selftest: the tag changed from $TAG to $TAG2, expected the wrong state"
else
    [ "$TAG2" != "$TAG" ] || fail "the kind button did not scroll the entry's tag: still $TAG"
    echo "  the kind button scrolled the tag: $TAG -> $TAG2"
fi
# The moved member follows the tag: an oak leaf is a member of the first tag
# (completes_find_tree_tutorial includes leaves) and not of the next one (logs),
# so it must stay while a log moves - the differential that proves the filter
# reads the scrolled tag and not the first one.
# The destination first: a matching label moves the item the moment both exist.
ctl command "execute in minecraft:the_end run setblock $SX 102 $TZ minecraft:chest" >/dev/null
ctl wait 6 >/dev/null
ctl command "item replace block $SX 101 $TZ container.0 with minecraft:oak_log 16" >/dev/null
ctl command "item replace block $SX 101 $TZ container.1 with minecraft:oak_wood 16" >/dev/null
ctl command "item replace block $SX 101 $TZ container.2 with minecraft:stone 16" >/dev/null
ctl command "item replace block $SX 101 $TZ container.3 with minecraft:oak_leaves 16" >/dev/null
ctl wait 30 >/dev/null
MOVED_LOG=$(count_in 102 "$TZ" minecraft:oak_log)
MOVED_WOOD=$(count_in 102 "$TZ" minecraft:oak_wood)
STONE_MOVED=$(count_in 102 "$TZ" minecraft:stone)
LEAVES_MOVED=$(count_in 102 "$TZ" minecraft:oak_leaves)
[ "$MOVED_LOG" -gt 0 ] || fail "an oak-log entry under tag moved nothing: the filter is vacuous"
[ "$MOVED_WOOD" -gt 0 ] || fail "an oak wood, a member of the entry's tag, did not move"
[ "$STONE_MOVED" = 0 ] \
    || fail "the item-tag entry moved $STONE_MOVED stone, expected a non-member to stay"
[ "$LEAVES_MOVED" = 0 ] \
    || fail "after the scroll to $TAG2 an oak leaf moved ($LEAVES_MOVED): the first tag still matches"
echo "  item-tag entry: $MOVED_LOG oak log + $MOVED_WOOD oak wood moved, the stone and the oak leaf stayed"

echo "== S: a bucket under the tag kind matches one of the fluid's own tags =="
# Upstream's `FluidTagFilterExtra` is filled from the fluid a bucket puts in the
# ghost slot (`initTag` keeps the fluid's first tag) and the tag kind matches its
# members. The click sets the tag (shown beside the entry), a lava bucket then
# crosses a lava cauldron, and a tag the fluid is not in moves nothing.
SZ=10
set_cauldron "$SX" 101 "$SZ" minecraft:cauldron
stand_at "$SZ"
hold_label "$FLUID_EXTRACT"
ctl look-at-block "$SX" 101 "$SZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$SZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$SZ" "$FLUID_EXTRACT"
info "$SX" 101 "$SZ" up
[ "$FLOW" = fluid_extract ] || fail "the label on the top face reads flow=$FLOW, expected fluid_extract"
label_cmd amount "$SX" 101 "$SZ" up 9
label_cmd type "$SX" 101 "$SZ" up tag
info "$SX" 101 "$SZ" up
[ "$TYPE" = tag ] || fail "the fluid label's filter type is $TYPE, expected tag"
menu_click_bucket "$SZ" minecraft:lava_bucket minecraft:lava_bucket \
    "tag-bucket-filter-selftest$SELFTEST.png" 0
info "$SX" 101 "$SZ" up
case "$INFO_LINE" in
    *slot0=minecraft:lava,1000@*) ;;
    *) fail "the bucket entry carries no tag: $INFO_LINE" ;;
esac
echo "  the bucket entry carries the fluid's tag: ${INFO_LINE#*[}"
# The destination first: with the source already full, the label moves it the
# moment the destination appears, and the destination's setup read would see it.
# The whitelist is turned on only after both cauldrons stand: while the mode is
# the default blacklist the tag entry refuses the lava, so no activation can
# land between a setup write and its read-back (measured: the source read back
# empty before this).
set_cauldron "$SX" 102 "$SZ" minecraft:cauldron
set_cauldron "$SX" 101 "$SZ" minecraft:lava_cauldron
label_cmd filter "$SX" 101 "$SZ" up whitelist
ctl wait 40 >/dev/null
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the tag entry moved no lava"
    [ "$(cauldron_block "$SX" 102 "$SZ")" = minecraft:cauldron ] \
        || fail "tag extra selftest: the tag entry moved lava, expected the wrong state"
else
    [ "$(cauldron_block "$SX" 102 "$SZ")" = minecraft:lava_cauldron ] \
        || fail "a lava-bucket entry under tag moved nothing: $(cauldron_block "$SX" 102 "$SZ")"
    [ "$(cauldron_block "$SX" 101 "$SZ")" = minecraft:cauldron ] \
        || fail "the source did not drain for the tag entry"
    echo "  lava-bucket entry under tag: the whole level crossed the face"
    # The differential: an entry naming a tag the lava is not in moves nothing.
    label_cmd entry "$SX" 101 "$SZ" up 0 minecraft:water
    set_cauldron "$SX" 102 "$SZ" minecraft:cauldron
    set_cauldron "$SX" 101 "$SZ" minecraft:lava_cauldron
    ctl wait 60 >/dev/null
    [ "$(cauldron_block "$SX" 102 "$SZ")" = minecraft:cauldron ] \
        || fail "a tag the lava is not in moved it: $(cauldron_block "$SX" 102 "$SZ")"
    [ "$(cauldron_block "$SX" 101 "$SZ")" = minecraft:lava_cauldron ] \
        || fail "the source lost lava to a non-member tag"
    echo "  non-member tag: nothing moved in 60 ticks"
fi

echo "== R: a bucket in a fluid label's grid names the fluid it holds =="
# Upstream's fluid filter takes an ItemStack in its ghost slot and stores the
# FluidStack its item-fluid capability holds, the amount becoming the
# exact/regulating number (`FluidFilter.setFilter`). Here a bucket clicked into
# the label menu's grid must name its fluid, and the label must then cross a
# cauldron level only for the fluid it names. The across-the-face block is
# placed after each menu session: a covered face cannot be clicked.
RZ=-4
set_cauldron "$SX" 101 "$RZ" minecraft:cauldron
stand_at "$RZ"
hold_label "$FLUID_EXTRACT"
ctl look-at-block "$SX" 101 "$RZ" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$RZ" up >/dev/null
ctl wait 6 >/dev/null
attach_click "$RZ" "$FLUID_EXTRACT"
info "$SX" 101 "$RZ" up
[ "$FLOW" = fluid_extract ] || fail "the label on the top face reads flow=$FLOW, expected fluid_extract"
label_cmd amount "$SX" 101 "$RZ" up 9
label_cmd filter "$SX" 101 "$RZ" up whitelist
menu_click_bucket "$RZ" minecraft:water_bucket minecraft:water_bucket
info "$SX" 101 "$RZ" up
[ "$ENTRIES" = 1 ] || fail "the water bucket click left $ENTRIES entries, expected 1"
case "$INFO_LINE" in
    *slot0=minecraft:water,1000*) ;;
    *) fail "the water bucket entry is not minecraft:water,1000: $INFO_LINE" ;;
esac
echo "  water bucket in the grid: the entry reads minecraft:water,1000"
# The client half draws that entry as the fluid, not as its bucket: the frame
# with the entry and the frame after clearing it differ over the slot. (The
# figure itself - a water-blue square - is read-open after the run.)
FLUID_DIFF=$(python3 "$PORT/tools/png_diff.py" \
    "$SHOT_DIR/fluid-filter-selftest$SELFTEST.png" \
    "$SHOT_DIR/fluid-filter-selftest$SELFTEST-cleared.png" \
    | sed -n 's/^diff=\([0-9][0-9]*\).*/\1/p')
[ -n "$FLUID_DIFF" ] || fail "the fluid frame comparison printed no diff"
[ "$FLUID_DIFF" -ge 100 ] \
    || fail "the fluid entry drew nothing: only $FLUID_DIFF pixels differ between the drawn and cleared frames"
echo "  the fluid entry draws $FLUID_DIFF pixels over its slot"
set_cauldron "$SX" 101 "$RZ" minecraft:lava_cauldron
set_cauldron "$SX" 102 "$RZ" minecraft:cauldron
ctl wait 60 >/dev/null
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the water entry moved the lava"
    [ "$(cauldron_block "$SX" 102 "$RZ")" = minecraft:lava_cauldron ] \
        || fail "fluid entry selftest: the water entry moved nothing, expected the wrong state"
else
    [ "$(cauldron_block "$SX" 102 "$RZ")" = minecraft:cauldron ] \
        || fail "a water entry moved lava: $(cauldron_block "$SX" 102 "$RZ")"
    [ "$(cauldron_block "$SX" 101 "$RZ")" = minecraft:lava_cauldron ] \
        || fail "the source lost lava to a water entry"
    echo "  water-bucket entry: nothing moved in 60 ticks"
fi
# The differential: the same menu click with a lava bucket names lava, and the
# whole level crosses. The upper cauldron is taken away for the click and put
# back afterwards (an empty cauldron drops nothing).
ctl command "execute in minecraft:the_end run setblock $SX 102 $RZ minecraft:air" >/dev/null
ctl wait 6 >/dev/null
menu_click_bucket "$RZ" minecraft:lava_bucket minecraft:lava_bucket
info "$SX" 101 "$RZ" up
case "$INFO_LINE" in
    *slot0=minecraft:lava,1000*) ;;
    *) fail "the lava bucket entry is not minecraft:lava,1000: $INFO_LINE" ;;
esac
# The source is still full from the refused window: empty it before the
# destination is set up, or the first activation lands inside the setup read.
# The lava entry is active now, so the label would move the lava between a
# setup write and its read-back: refuse it (blacklist) while the cauldrons are
# written, then turn the whitelist on.
label_cmd filter "$SX" 101 "$RZ" up blacklist
set_cauldron "$SX" 101 "$RZ" minecraft:cauldron
set_cauldron "$SX" 102 "$RZ" minecraft:cauldron
set_cauldron "$SX" 101 "$RZ" minecraft:lava_cauldron
label_cmd filter "$SX" 101 "$RZ" up whitelist
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 "$RZ")" = minecraft:lava_cauldron ] \
    || fail "the lava-bucket entry did not cross the level: $(cauldron_block "$SX" 102 "$RZ")"
[ "$(cauldron_block "$SX" 101 "$RZ")" = minecraft:cauldron ] \
    || fail "the source did not drain for the lava-bucket entry"
echo "  lava-bucket entry: the whole lava level crossed the face"

echo "== Q: the fluid filter's tag and exact_count kinds move a cauldron =="
# The fluid half of the filter's two remaining kinds, in the cauldron geometry of
# K: the label sits on the top face of the lower cauldron and joins it to the one
# above. Both rules are carried (and unit-tested); this is their in-game proof.
# Q1 - the tag kind: a whitelist naming a fluid tag the lava is NOT in moves
# nothing, then a tag it is in moves the whole level at amount 9.
attach_cauldron_top 20 minecraft:cauldron minecraft:cauldron "$FLUID_EXTRACT" fluid_extract
label_cmd amount "$SX" 101 20 up 9
label_cmd filter "$SX" 101 20 up whitelist
label_cmd type "$SX" 101 20 up tag
info "$SX" 101 20 up
[ "$TYPE" = tag ] || fail "the fluid label's filter type is $TYPE, expected tag"
label_cmd entry "$SX" 101 20 up 0 minecraft:water
set_cauldron "$SX" 101 20 minecraft:lava_cauldron
ctl wait 60 >/dev/null
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting a non-member fluid tag moved lava"
    [ "$(cauldron_block "$SX" 102 20)" = minecraft:lava_cauldron ] \
        || fail "fluid tag selftest: the non-member tag moved nothing, expected the wrong state"
else
    [ "$(cauldron_block "$SX" 102 20)" = minecraft:cauldron ] \
        || fail "a fluid tag the lava is not in moved it: $(cauldron_block "$SX" 102 20)"
    [ "$(cauldron_block "$SX" 101 20)" = minecraft:lava_cauldron ] \
        || fail "the source lost lava to a non-member fluid tag"
    echo "  non-matching fluid tag: nothing moved in 60 ticks"
fi
label_cmd entry "$SX" 101 20 up 0 minecraft:lava
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 20)" = minecraft:lava_cauldron ] \
    || fail "a fluid tag the lava is in moved nothing: the filter is vacuous"
[ "$(cauldron_block "$SX" 101 20)" = minecraft:cauldron ] \
    || fail "the source did not drain for a matching fluid tag"
echo "  matching fluid tag: the whole lava level crossed the face"

# Q2 - the exact-count kind: an entry above the amount-rule budget moves nothing
# (upstream's own cap), one the source cannot supply moves nothing either, and an
# entry of exactly the level moves exactly one lava level in one activation.
attach_cauldron_top 8 minecraft:cauldron minecraft:cauldron "$FLUID_EXTRACT" fluid_extract
label_cmd filter "$SX" 101 8 up whitelist
label_cmd type "$SX" 101 8 up exact_count
info "$SX" 101 8 up
[ "$TYPE" = exact_count ] || fail "the fluid label's filter type is $TYPE, expected exact_count"
label_cmd amount "$SX" 101 8 up 9
label_cmd entry "$SX" 101 8 up 0 minecraft:lava 1500
set_cauldron "$SX" 101 8 minecraft:lava_cauldron
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 8)" = minecraft:cauldron ] \
    || fail "an exact entry of 1500 mB moved from a 1000 mB budget"
[ "$(cauldron_block "$SX" 101 8)" = minecraft:lava_cauldron ] \
    || fail "the source lost lava to an entry above its budget"
echo "  exact 1500 mB at a 1000 mB budget: nothing moved"
label_cmd amount "$SX" 101 8 up 15
info "$SX" 101 8 up
[ "$PER_OP" = 1600 ] || fail "amount 15 gives $PER_OP mB, expected 1600"
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 8)" = minecraft:cauldron ] \
    || fail "an exact entry the source cannot supply moved something"
[ "$(cauldron_block "$SX" 101 8)" = minecraft:lava_cauldron ] \
    || fail "the source lost lava to an exact entry it cannot supply"
echo "  exact 1500 mB at a 1600 mB budget: still nothing (the source holds 1000)"
label_cmd entry "$SX" 101 8 up 0 minecraft:lava 1000
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 8)" = minecraft:lava_cauldron ] \
    || fail "an exact entry of 1000 mB moved nothing"
[ "$(cauldron_block "$SX" 101 8)" = minecraft:cauldron ] \
    || fail "the source did not drain for an exact 1000 mB move"
echo "  exact 1000 mB: exactly one lava level crossed in one activation"

echo "== P: a filter entry that carries components names that exact stack =="
# Upstream's item filter compares item identity (ItemStack.isSameItem) while its
# fluid filter compares components (FluidStack.isFluidEqual). A filter slot holds
# a real stack, so an entry made from one keeps its components; this port then
# names exactly that stack, and a command-made entry (no components) keeps the
# item rule. SELFTEST=1 asserts the plain stone moved too (must FAIL).
attach_top -10
label_cmd filter "$SX" 101 -10 up whitelist
label_cmd speed "$SX" 101 -10 up 38
label_cmd amount "$SX" 101 -10 up 63
# The named stack goes into filter slot 0 through the menu: the only path that
# can carry components into an entry.
stand_at -10
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 -10 up >/dev/null
ctl interact "$SX" 101 -10 up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null || fail "the accessor did not open the label menu"
ctl wait 4 >/dev/null
ctl command "item replace entity @s hotbar.1 with minecraft:stone[custom_data={marker:1}] 1" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
[ "$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].item // empty')" = minecraft:stone ] \
    || fail "the named stone is not in the filter grid"
ctl screenshot "$SHOT_DIR/component-filter-selftest$SELFTEST.png" >/dev/null
echo "  screenshot: $SHOT_DIR/component-filter-selftest$SELFTEST.png sha256 $(sha256sum "$SHOT_DIR/component-filter-selftest$SELFTEST.png" | cut -d' ' -f1)"
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 -10 up
[ "$ENTRIES" = 1 ] || fail "the filter has $ENTRIES entries, expected 1"
# Two stones that differ only in a component: the named one in slot 1, the plain in 0.
ctl command "item replace block $SX 101 -10 container.0 with minecraft:stone 16" >/dev/null
ctl command "item replace block $SX 101 -10 container.1 with minecraft:stone[custom_data={marker:1}] 16" >/dev/null
ctl wait 20 >/dev/null
NAMED_MOVED=$(count_in 102 -10 minecraft:stone)
PLAIN_LEFT=$(count_in 101 -10 minecraft:stone)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the plain stone moved for a named entry"
    [ "$NAMED_MOVED" -gt 16 ] \
        || fail "component selftest: $NAMED_MOVED items moved, expected the wrong count"
else
    [ "$NAMED_MOVED" = 16 ] \
        || fail "the named entry moved $NAMED_MOVED items, expected only the 16 named ones"
    [ "$PLAIN_LEFT" = 16 ] \
        || fail "the plain stone moved too ($PLAIN_LEFT left), expected the named entry to skip it"
    echo "  named entry: 16 named moved, the 16 plain stayed"
fi
# The differential: a command-made entry carries no components and keeps the item rule.
label_cmd clear "$SX" 101 -10 up 0
label_cmd entry "$SX" 101 -10 up 0 minecraft:stone
ctl wait 20 >/dev/null
BOTH=$(count_in 102 -10 minecraft:stone)
[ "$BOTH" -gt 16 ] \
    || fail "a plain entry moved nothing more ($BOTH), expected it to take the plain stone too"
echo "  plain entry: $BOTH moved, both stones match"

echo "== O: the exact-count filter moves exactly its number, gathered across slots =="
# Upstream's EXACT_COUNT moves the entry's number, gathered from several source
# slots, and only when the whole amount can be inserted. The source holds 32
# stone in two slots: an entry of 40 cannot be gathered, an entry of 32 moves
# exactly 32 in one activation, and a destination with 20 free takes nothing.
attach_top -16
label_cmd filter "$SX" 101 -16 up whitelist
label_cmd type "$SX" 101 -16 up exact_count
info "$SX" 101 -16 up
[ "$TYPE" = exact_count ] || fail "the label's filter type is $TYPE, expected exact_count"
label_cmd amount "$SX" 101 -16 up 63
ctl command "item replace block $SX 101 -16 container.0 with minecraft:stone 16" >/dev/null
ctl command "item replace block $SX 101 -16 container.1 with minecraft:stone 16" >/dev/null
ctl wait 6 >/dev/null
[ "$(count_in 101 -16 minecraft:stone)" = 32 ] || fail "the source chest does not hold 32 stone"
label_cmd entry "$SX" 101 -16 up 0 minecraft:stone 40
ctl wait 25 >/dev/null
DEST40=$(count_in 102 -16 minecraft:stone)
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the 40-entry moved from a 32 source"
    [ "$DEST40" -gt 0 ] \
        || fail "exact selftest: $DEST40 items moved for an entry the source cannot supply, expected the wrong count"
else
    [ "$DEST40" = 0 ] || fail "an entry of 40 moved $DEST40 items from a source holding 32"
    [ "$(count_in 101 -16 minecraft:stone)" = 32 ] || fail "the source lost items to a 40-entry"
    echo "  entry 40: nothing moved, the source still holds 32"
fi
label_cmd entry "$SX" 101 -16 up 0 minecraft:stone 32
ctl wait 25 >/dev/null
DEST32=$(count_in 102 -16 minecraft:stone)
[ "$DEST32" = 32 ] || fail "the 32-entry moved $DEST32 items, expected exactly 32"
[ "$(count_in 101 -16 minecraft:stone)" = 0 ] || fail "the source was not emptied by the 32-entry"
echo "  entry 32: exactly 32 in one activation (the source is empty, the destination holds 32)"

# All or nothing: a destination with 20 free refuses the whole 32.
for SLOT in $(seq 0 25); do
    ctl command "item replace block $SX 102 -16 container.$SLOT with minecraft:stone 64" >/dev/null
done
ctl command "item replace block $SX 102 -16 container.26 with minecraft:stone 44" >/dev/null
ctl command "item replace block $SX 101 -16 container.0 with minecraft:stone 16" >/dev/null
ctl command "item replace block $SX 101 -16 container.1 with minecraft:stone 16" >/dev/null
ctl wait 6 >/dev/null
FULL=$(count_in 102 -16 minecraft:stone)
[ "$FULL" = 1708 ] || fail "the destination holds $FULL, expected 1708 (20 free)"
ctl wait 25 >/dev/null
[ "$(count_in 102 -16 minecraft:stone)" = 1708 ] \
    || fail "a partial exact insert was kept: $(count_in 102 -16 minecraft:stone) in the destination"
[ "$(count_in 101 -16 minecraft:stone)" = 32 ] || fail "the source lost items to an aborted exact move"
echo "  a destination with 20 free took nothing of the 32 (the transaction aborted)"
label_cmd type "$SX" 101 -16 up normal
ctl wait 45 >/dev/null
[ "$(count_in 102 -16 minecraft:stone)" = 1728 ] \
    || fail "a normal kind did not fill the destination: $(count_in 102 -16 minecraft:stone)"
[ "$(count_in 101 -16 minecraft:stone)" = 12 ] || fail "the normal differential left the wrong source count"
echo "  the normal kind in the same geometry moves 20: the abort was exact_count's rule"

echo "== M: the label's menu opens and its slots edit the label =="
# Upstream configures a label in a Titanium addon container: a filter grid, a
# whitelist button, a filter-kind scroll and amount/speed upgrade slots holding
# copies of the label item. Here the same widgets are a chest menu this mod
# opens: the accessor right-clicks the labelled face and the stock chest screen
# shows the title and every slot.
MENU_Z=-8
lower_chest "$MENU_Z"
stand_at "$MENU_Z"
hold_label
ctl look-at-block "$SX" 101 "$MENU_Z" up >/dev/null
ctl wait 2 >/dev/null
ctl interact "$SX" 101 "$MENU_Z" up >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$ok" = 1 ] || fail "the label for the menu phase was not attached"

# The accessor opens the menu; the chest behind it must not open instead.
ctl command "item replace entity @s hotbar.0 with transfer_labels:label_accessor 1" >/dev/null
ctl wait 4 >/dev/null
ctl select transfer_labels:label_accessor >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$MENU_Z" up >/dev/null
ctl interact "$SX" 101 "$MENU_Z" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null || fail "the accessor did not open a menu"
ctl wait 4 >/dev/null
SCREEN=$(ctl screen)
TITLE=$(jq -r '[.title[]?.text] | join("")' <<<"$SCREEN")
[ "$TITLE" = "Transfer Label: $SX, 101, $MENU_Z up" ] \
    || fail "the menu title is '$TITLE', expected the label's own"
[ "$(jq -r '.screen' <<<"$SCREEN")" = container ] \
    || fail "the open screen is $(jq -r '.screen' <<<"$SCREEN"), expected container"
[ "$(jq '[.slots[]] | length' <<<"$SCREEN")" = 90 ] \
    || fail "the menu has $(jq '[.slots[]] | length' <<<"$SCREEN") slots, expected 90 (54 + 36)"
[ "$(jq '[.slots[] | select(.slot >= 300)] | length' <<<"$SCREEN")" = 54 ] \
    || fail "the menu's own part has $(jq '[.slots[] | select(.slot >= 300)] | length' <<<"$SCREEN") slots, expected 54"
echo "  menu open: title '$TITLE', 54 + 36 slots"

# The frame is part of this run's visual evidence (read-open after the run).
ctl screenshot "$SHOT_DIR/menu-open-selftest$SELFTEST.png" >/dev/null
echo "  screenshot: $SHOT_DIR/menu-open-selftest$SELFTEST.png sha256 $(sha256sum "$SHOT_DIR/menu-open-selftest$SELFTEST.png" | cut -d' ' -f1)"

# The filter grid takes a stack and gives it back.
ctl command "item replace entity @s hotbar.1 with minecraft:dirt 16" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$ENTRIES" = 1 ] || fail "the filter grid holds $ENTRIES entries, expected 1"
[ "$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].item')" = minecraft:dirt ] \
    || fail "filter slot 0 does not show the dirt"
ctl click-slot 300 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 1 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$ENTRIES" = 0 ] || fail "taking the stack back left $ENTRIES entries"
echo "  filter grid: dirt in, dirt out"

# The other click modes (vanilla's ClickType): shift-click moves a whole stack
# between the inventory and the grid, a number key swaps the hovered slot with
# a hotbar slot, and the drop key throws one item out of the hovered slot.
ctl click-slot 1 shift >/dev/null
ctl wait 4 >/dev/null
SHIFT_IN=$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].count // 0')
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest, must fail) asserting the shifted stack did not move"
    [ "$SHIFT_IN" = 0 ] \
        || fail "click selftest: the stack moved ($SHIFT_IN in the grid), expected the wrong state"
else
    [ "$SHIFT_IN" = 16 ] || fail "a shift-click moved $SHIFT_IN into the grid, expected 16"
    [ "$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "minecraft:dirt") | .count] | add // 0')" = 0 ] \
        || fail "the dirt stayed in the inventory after the shift-click"
fi
ctl click-slot 300 shift >/dev/null
ctl wait 4 >/dev/null
[ "$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].count // 0')" = 0 ] \
    || fail "the shift-click back left the grid filled"
[ "$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "minecraft:dirt") | .count] | add // 0')" = 16 ] \
    || fail "the shifted dirt did not come back to the inventory"
info "$SX" 101 "$MENU_Z" up
[ "$ENTRIES" = 0 ] || fail "the grid still holds $ENTRIES entries after the shift round trip"
echo "  shift-click: 16 into the grid and back, the inventory whole"

# A number key over a hovered slot: `click-at` is a real window click, so the
# pointer stays on the slot it clicked (click-slot restores it afterwards). The
# cursor stays empty throughout: the hotbar key is refused while it carries a
# stack, and a mod menu's client prediction does not empty it (measured: after
# a place the client still carried the stack, run 49994795359).
ctl command "item replace entity @s hotbar.1 with minecraft:dirt 5" >/dev/null
ctl wait 4 >/dev/null
SLOT_XY=$(ctl ui | jq -r '[.widgets[] | select(.id == "slot-300")][0].bounds | "\(((.[0] + 8) | round)) \(((.[1] + 8) | round))"')
ctl click-at $SLOT_XY >/dev/null
ctl wait 4 >/dev/null
[ "$(ctl screen | jq -r '[.slots[] | select(.slot == 1)][0].count // 0')" = 5 ] \
    || fail "hotbar slot 1 lost its five dirt before the swap"
# Key 2 is hotbar slot 1 (key 1 is slot 0, which holds the accessor).
ctl key 2 tap >/dev/null
ctl wait 4 >/dev/null
GRID=$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].count // 0')
HOTBAR1=$(ctl screen | jq -r '[.slots[] | select(.slot == 1)][0].count // 0')
CARRIED=$(ctl inventory | jq -r '.carried.count // 0')
[ "$GRID" = 5 ] \
    || fail "the number key did not put the hotbar stack in the grid (grid=$GRID hotbar1=$HOTBAR1 carried=$CARRIED)"
[ "$HOTBAR1" = 0 ] \
    || fail "the number key left the hotbar stack (grid=$GRID hotbar1=$HOTBAR1 carried=$CARRIED)"
ctl key 2 tap >/dev/null
ctl wait 4 >/dev/null
GRID=$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].count // 0')
HOTBAR1=$(ctl screen | jq -r '[.slots[] | select(.slot == 1)][0].count // 0')
[ "$GRID" = 0 ] && [ "$HOTBAR1" = 5 ] \
    || fail "the second number key did not swap back (grid=$GRID hotbar1=$HOTBAR1)"
ctl key 2 tap >/dev/null
ctl wait 4 >/dev/null
echo "  number key: the hovered grid slot swaps with the hotbar both ways"

# The drop key throws one item of the hovered slot into the world.
DROPS_BEFORE=$(ctl entities 8 minecraft:item | jq '.entities | length')
ctl key q tap >/dev/null
ctl wait 10 >/dev/null
[ "$(ctl screen | jq -r '[.slots[] | select(.slot == 300)][0].count // 0')" = 4 ] \
    || fail "the drop key did not take one item out of the grid"
[ "$(ctl entities 8 minecraft:item | jq '.entities | length')" -gt "$DROPS_BEFORE" ] \
    || fail "no item entity appeared for the dropped item"
echo "  drop key: one item left the grid and appeared in the world"
# Clear the rest of the grid entry.
ctl click-slot 300 shift >/dev/null
ctl wait 4 >/dev/null

# The whitelist button turns the filter around.
ctl click-slot 320 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
if [ "$SELFTEST" = 1 ]; then
    echo "(menu selftest: asserting the whitelist click did not turn the filter)"
    [ "$MODE" = blacklist ] || fail "menu selftest: the filter turned to $MODE, expected the wrong mode"
else
    [ "$MODE" = whitelist ] || fail "the whitelist button left the filter $MODE"
fi
ctl click-slot 320 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$MODE" = blacklist ] || fail "the whitelist button did not turn back: $MODE"
echo "  whitelist button: blacklist -> whitelist -> blacklist"

# The filter-kind button cycles the three carried kinds.
for WANT in mod regulating normal; do
    ctl click-slot 321 >/dev/null
    ctl wait 4 >/dev/null
    info "$SX" 101 "$MENU_Z" up
    [ "$TYPE" = "$WANT" ] || fail "the kind button gave $TYPE, expected $WANT"
done
echo "  kind button: normal -> mod -> regulating -> normal"

# The upgrade slots hold copies of the label item and drive the label's rate.
ctl command "item replace entity @s hotbar.2 with $LABEL 5" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 2 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 322 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$AMOUNT" = 5 ] || fail "the amount slot left amount=$AMOUNT, expected 5"
SLOT322=$(ctl screen | jq -c '[.slots[] | select(.slot == 322)][0]')
echo "  amount slot: $SLOT322"
[ "$(jq -r '.count' <<<"$SLOT322")" = 5 ] \
    || fail "the amount slot does not show the five label items: $SLOT322"
[ "$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "'"$LABEL"'") | .count] | add // 0')" = 0 ] \
    || fail "the hand kept label items after the amount slot took them"
# A right click with an empty cursor takes vanilla's half: five splits three
# (cursor) and two (slot). The runtime pins the rule.
ctl click-slot 322 right >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$AMOUNT" = 2 ] || fail "a right click on the amount slot left amount=$AMOUNT, expected 2"
ctl click-slot 2 >/dev/null
ctl wait 4 >/dev/null
[ "$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "'"$LABEL"'") | .count] | add // 0')" = 3 ] \
    || fail "the label items taken out of the amount slot did not reach the hand"
# Put them back: the slot returns to five.
ctl click-slot 2 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 322 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$AMOUNT" = 5 ] || fail "the returned items left amount=$AMOUNT, expected 5"
ctl command "item replace entity @s hotbar.3 with $LABEL 1" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 3 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 323 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$SPEED" = 1 ] || fail "the speed slot left speed=$SPEED, expected 1"
ctl command "item replace entity @s hotbar.3 with $LABEL 1" >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 3 >/dev/null
ctl wait 4 >/dev/null
ctl click-slot 323 >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$SPEED" = 2 ] || fail "the second speed item left speed=$SPEED, expected 2"
[ "$INTERVAL" = 19 ] || fail "two speed items give interval=$INTERVAL, expected 19"
echo "  upgrade slots: amount 5 (a right click takes half), speed 2, interval 19"

# Closing keeps what the menu changed.
ctl close >/dev/null
ctl wait 6 >/dev/null
info "$SX" 101 "$MENU_Z" up
[ "$AMOUNT" = 5 ] && [ "$SPEED" = 2 ] && [ "$MODE" = blacklist ] && [ "$TYPE" = normal ] \
    || fail "the closed menu's changes did not stay: $INFO_LINE"
echo "  closed: amount=5 speed=2 mode=blacklist type=normal stay on the label"

# The other route upstream has: a label in hand opens the same menu (the click
# is cancelled, so the label is not used up).
ctl command "item replace entity @s hotbar.4 with $LABEL 1" >/dev/null
ctl wait 4 >/dev/null
ctl select "$LABEL" >/dev/null
ctl wait 2 >/dev/null
ctl look-at-block "$SX" 101 "$MENU_Z" up >/dev/null
ctl interact "$SX" 101 "$MENU_Z" up >/dev/null
ctl wait-for screen container --timeout 10 >/dev/null || fail "a label in hand did not open the menu"
MENU2=$(ctl screen | jq -r '[.title[]?.text] | join("")')
[ "$MENU2" = "Transfer Label: $SX, 101, $MENU_Z up" ] \
    || fail "the label-in-hand menu title is '$MENU2'"
[ "$(ctl inventory | jq '[.hotbar[], .main[] | select(.item == "'"$LABEL"'") | .count] | add // 0')" -ge 1 ] \
    || fail "opening the menu with a label in hand used the label up"
ctl close >/dev/null
ctl wait 6 >/dev/null
echo "  a label in hand opens the menu too, and is not used up"

echo "== N: the tag filter matches every item in the named tag =="
# Upstream's TAG kind keeps an item in the filter slot and scrolls one of its
# tags; the command is this port's configuration route, so an entry names the
# tag itself. oak_log is a member of minecraft:logs and not of minecraft:planks.
attach_top -14
label_cmd filter "$SX" 101 -14 up whitelist
label_cmd type "$SX" 101 -14 up tag
info "$SX" 101 -14 up
[ "$TYPE" = tag ] || fail "the label's filter type is $TYPE, expected tag"
label_cmd entry "$SX" 101 -14 up 0 minecraft:planks
fill_source -14 minecraft:oak_log 16
ctl wait 60 >/dev/null
NONMATCH=$(count_in 102 -14 minecraft:oak_log)
if [ "$SELFTEST" = 1 ]; then
    echo "(tag selftest: asserting a tag the item is not in moved items)"
    [ "$NONMATCH" -gt 0 ] \
        || fail "tag selftest: $NONMATCH items moved for a tag the item is not in, expected the wrong count"
else
    [ "$NONMATCH" = 0 ] \
        || fail "a tag the item is not in moved $NONMATCH items"
    echo "  non-matching tag: 0 moved in 60 ticks"
fi
label_cmd entry "$SX" 101 -14 up 0 minecraft:logs
ctl wait 40 >/dev/null
MATCH=$(count_in 102 -14 minecraft:oak_log)
[ "$MATCH" -gt 0 ] || fail "a matching tag moved nothing: the filter is vacuous"
echo "  matching tag: $MATCH moved"
label_cmd filter "$SX" 101 -14 up blacklist
BEFORE=$(count_in 102 -14 minecraft:oak_log)
ctl wait 40 >/dev/null
[ "$(count_in 102 -14 minecraft:oak_log)" = "$BEFORE" ] \
    || fail "a blacklist naming the item's tag still let it through"
echo "  blacklist of the same tag: still $BEFORE, nothing more"

echo "== B: one item per 20 game ticks =="
attach_top -12
info "$SX" 101 -12 up
[ "$INTERVAL" = 20 ] || fail "a fresh label's interval is $INTERVAL ticks, expected 20"
[ "$PER_OP" = 1 ] || fail "a fresh label moves $PER_OP items an operation, expected 1"
fill_source -12 minecraft:cobblestone 64
ctl wait 20 >/dev/null
read_off_boundary "$SX" 101 -12 up
T0=$TICKS
C0=$DEST
ctl wait 200 >/dev/null
read_off_boundary "$SX" 101 -12 up
T1=$TICKS
C1=$DEST
WANT=$((T1 / 20 - T0 / 20))
[ "$((C1 - C0))" = "$WANT" ] \
    || fail "$((C1 - C0)) items moved over $((T1 - T0)) ticks, expected $WANT (one per 20 ticks)"
[ "$WANT" -ge 5 ] || fail "only $WANT activations in the window: the scenario measured nothing"
if [ "$SELFTEST" = 1 ]; then
    echo "(selftest: asserting one item more than the ticks allow)"
    [ "$((C1 - C0))" = "$((WANT + 1))" ] || fail "selftest: $((C1 - C0)) items moved, expected the wrong count"
fi
echo "  ticks $T0..$T1: $WANT activations, $((C1 - C0)) items moved"

echo "== C: a whitelist naming another item moves nothing, then the right one moves =="
attach_top -6
label_cmd filter "$SX" 101 -6 up whitelist
label_cmd entry "$SX" 101 -6 up 0 minecraft:dirt
info "$SX" 101 -6 up
[ "$MODE" = whitelist ] || fail "the label's mode is $MODE, expected whitelist"
fill_source -6 minecraft:cobblestone 64
ctl wait 60 >/dev/null
[ "$(count_in 102 -6 minecraft:cobblestone)" = 0 ] \
    || fail "a whitelist naming dirt let cobblestone through"
echo "  whitelist dirt: 0 cobblestone moved in 60 ticks"
label_cmd clear "$SX" 101 -6 up 0
label_cmd entry "$SX" 101 -6 up 0 minecraft:cobblestone
ctl wait 40 >/dev/null
MOVED=$(count_in 102 -6 minecraft:cobblestone)
[ "$MOVED" -gt 0 ] || fail "a whitelist naming cobblestone moved nothing"
echo "  whitelist cobblestone: $MOVED moved"
label_cmd filter "$SX" 101 -6 up blacklist
label_cmd entry "$SX" 101 -6 up 1 minecraft:cobblestone
ctl wait 20 >/dev/null
BEFORE=$(count_in 102 -6 minecraft:cobblestone)
ctl wait 40 >/dev/null
[ "$(count_in 102 -6 minecraft:cobblestone)" = "$BEFORE" ] \
    || fail "a blacklist naming cobblestone still let it through"
echo "  blacklist cobblestone: still $BEFORE, nothing more"

echo "== D: speed 38 is one item a tick =="
attach_top 0
label_cmd speed "$SX" 101 0 up 38
info "$SX" 101 0 up
[ "$INTERVAL" = 1 ] || fail "speed 38 gives an interval of $INTERVAL ticks, expected 1"
fill_source 0 minecraft:cobblestone 64
ctl wait 4 >/dev/null
info "$SX" 101 0 up
T0=$TICKS
C0=$DEST
# Twenty ticks of window (plus the info round trips): a 64-item source covers it,
# and one item a tick over a shorter window is the same claim.
ctl wait 20 >/dev/null
info "$SX" 101 0 up
T1=$TICKS
C1=$DEST
[ "$((C1 - C0))" = "$((T1 - T0))" ] \
    || fail "$((C1 - C0)) items moved over $((T1 - T0)) ticks, expected one a tick"
[ "$((T1 - T0))" -ge 20 ] || fail "only $((T1 - T0)) ticks passed: the window measured nothing"
echo "  ticks $T0..$T1: $((C1 - C0)) items, one a tick"

echo "== E: amount 63 moves 64 items in one operation =="
attach_top 6
label_cmd amount "$SX" 101 6 up 63
info "$SX" 101 6 up
[ "$PER_OP" = 64 ] || fail "amount 63 moves $PER_OP items an operation, expected 64"
[ "$INTERVAL" = 20 ] || fail "the interval here is $INTERVAL, so the first read cannot be one operation"
fill_source 6 minecraft:cobblestone 64
# The first non-zero read is the first activation's whole haul: 5-tick polls
# cannot skip one of the 20-tick boundaries.
FIRST=0
for _ in $(seq 1 12); do
    ctl wait 5 >/dev/null
    FIRST=$(count_in 102 6 minecraft:cobblestone)
    [ "$FIRST" = 0 ] || break
done
[ "$FIRST" = 64 ] || fail "the first operation after the fill moved $FIRST items, expected 64"
echo "  the first activation carried all 64"

echo "== F: a regulating entry of 10 caps an operation at 4 and stops at 10 =="
attach_top 12
label_cmd filter "$SX" 101 12 up whitelist
label_cmd type "$SX" 101 12 up regulating
label_cmd entry "$SX" 101 12 up 0 minecraft:cobblestone 10
label_cmd amount "$SX" 101 12 up 63
info "$SX" 101 12 up
[ "$TYPE" = regulating ] || fail "the label's filter type is $TYPE, expected regulating"
[ "$AMOUNT" = 63 ] || fail "the label's amount is $AMOUNT, expected 63"
fill_source 12 minecraft:cobblestone 64
ctl wait 25 >/dev/null
EARLY=$(count_in 102 12 minecraft:cobblestone)
[ "$EARLY" != 10 ] && [ "$EARLY" -le 8 ] \
    || fail "after ~25 ticks the target holds $EARLY: the four-item cap did not hold"
[ "$EARLY" -gt 0 ] || fail "the regulating label moved nothing"
echo "  after ~25 ticks: $EARLY on the target (never 10, never 64)"
ctl wait 100 >/dev/null
SETTLED=$(count_in 102 12 minecraft:cobblestone)
[ "$SETTLED" = 10 ] || fail "the regulating filter settled at $SETTLED, expected 10"
ctl wait 40 >/dev/null
[ "$(count_in 102 12 minecraft:cobblestone)" = 10 ] || fail "the regulating filter went past 10"
echo "  settled at exactly 10 and stayed"

echo "== G: left-clicking the label removes it without breaking the block =="
attach_top 18
fill_source 18 minecraft:cobblestone 8
ctl wait 40 >/dev/null
[ "$(count_in 102 18 minecraft:cobblestone)" -gt 0 ] || fail "the label moved nothing before removal"
ctl command "execute in minecraft:the_end run setblock $SX 102 18 minecraft:air" >/dev/null
ctl wait 6 >/dev/null
stand_at 18
hold_label
CARRIED_BEFORE=$(carried_labels)
ctl look-at-block "$SX" 101 18 up >/dev/null
ctl wait 2 >/dev/null
ctl mouse left click >/dev/null
ctl wait 6 >/dev/null
[ "$(block_name "$SX" 101 18)" = "minecraft:chest" ] \
    || fail "the left click broke the labelled chest instead of taking the label"
expect_no_label "$SX" 101 18 up
CARRIED_AFTER=$(carried_labels)
[ "$CARRIED_AFTER" = "$((CARRIED_BEFORE + 1))" ] \
    || fail "the label carried $CARRIED_BEFORE items before the click and $CARRIED_AFTER after: expected one more"
echo "  the chest stands, the label is gone, $CARRIED_BEFORE -> $CARRIED_AFTER label items"

echo "== G2: a label is reconfigured only from within reach =="
# The commands edit a label a player names by coordinates; an edit from across the
# level would let anyone reconfigure (and later take) another player's label.
info "$SX" 101 0 up
AMOUNT_BEFORE=$AMOUNT
ctl command "execute in minecraft:the_end run fill $((SX + 6)) 100 -1 $((SX + 14)) 100 1 minecraft:stone" >/dev/null
ctl wait 6 >/dev/null
ctl command "execute in minecraft:the_end run tp @s $((SX + 10)).5 101 0.5" >/dev/null
ctl wait 6 >/dev/null
label_cmd amount "$SX" 101 0 up 5
# The refusal can lag: ask again (the edit is idempotent - it is refused) until
# the reply is in the log.
OUT=""
for _ in $(seq 1 8); do
    ctl wait 8 >/dev/null
    OUT=$(ctl messages 16 | jq -r '.chat[]' | grep -m1 'not within reach' || true)
    [ -n "$OUT" ] && break
    label_cmd amount "$SX" 101 0 up 5
done
[ -n "$OUT" ] || fail "an out-of-reach amount edit was not refused: $(ctl messages 16 | jq -r '.chat[]' | tail -3)"
info "$SX" 101 0 up
[ "$AMOUNT" = "$AMOUNT_BEFORE" ] || fail "an out-of-reach edit changed the label ($AMOUNT_BEFORE -> $AMOUNT)"
echo "  from ten blocks away: $OUT; the label still reads amount=$AMOUNT"
stand_at 0

echo "== G3: list prints one page, not the whole level =="
label_cmd list
PAGE=""
for _ in $(seq 1 8); do
    ctl wait 8 >/dev/null
    PAGE=$(ctl messages 40 | jq -r '.chat[]' | grep -m1 'transfer labels in this level (page' || true)
    [ -n "$PAGE" ] && break
    label_cmd list
done
[ -n "$PAGE" ] || fail "the list reply carries no page header: $(ctl messages 40 | jq -r '.chat[]' | tail -3)"
echo "  $PAGE"

echo "== I: an insert label fills the block it is stuck to from the block across the face =="
# Upstream's `ItemFilter.work` swaps source and destination for the insert item and
# nothing else: the same geometry, the same rate, the same filter. The label goes on
# the *top* face of the lower chest (the face this harness can always click), so the
# block across that face — the chest above, placed afterwards — is its source.
#
# I1 — the differential in this geometry: two chests, no label, nothing moves even
# with the source full.
pair 24
fill_at 102 24 minecraft:cobblestone 8
ctl wait 40 >/dev/null
[ "$(count_in 101 24 minecraft:cobblestone)" = 0 ] \
    || fail "the lower chest filled itself with no label in this geometry"
[ "$(count_in 102 24 minecraft:cobblestone)" = 8 ] \
    || fail "the upper chest lost items with no label in this geometry"
echo "  no label in this geometry: the lower holds 0, the upper 8"
# Clear the column (the contents spill as item entities; kill them) so the label can
# go on a bare face.
ctl command "execute in minecraft:the_end run fill $SX 101 24 $SX 102 24 minecraft:air" >/dev/null
ctl wait 6 >/dev/null
ctl command "execute in minecraft:the_end run kill @e[type=minecraft:item]" >/dev/null
ctl wait 6 >/dev/null

# I2 — the insert label: the upper chest's items drop into the labelled lower one.
attach_top 24 "$INSERT" insert
[ "$INTERVAL" = 20 ] || fail "an insert label's interval is $INTERVAL ticks, expected 20"
[ "$PER_OP" = 1 ] || fail "an insert label moves $PER_OP items an operation, expected 1"
fill_at 102 24 minecraft:cobblestone 32
ctl wait 20 >/dev/null
read_off_boundary "$SX" 101 24 up
T0=$TICKS
C0=$DEST
ctl wait 200 >/dev/null
read_off_boundary "$SX" 101 24 up
T1=$TICKS
C1=$DEST
WANT=$((T1 / 20 - T0 / 20))
[ "$((C1 - C0))" = "$WANT" ] \
    || fail "insert: $((C1 - C0)) items dropped over $((T1 - T0)) ticks, expected $WANT (one per 20 ticks)"
[ "$WANT" -ge 5 ] || fail "only $WANT activations in the window: the insert phase measured nothing"
# Conservation, and it must be exact: the source started with 32 and the sink with
# 0, so every item that left the source is on the sink (C1 counts everything that
# moved, including the activations before T0). Loss and duplication both fail here.
PAIR=$(stable_pair 101 102 24 minecraft:cobblestone) \
    || fail "the two chests never held still long enough to be read together"
SINK=$(echo "$PAIR" | cut -d' ' -f1)
SOURCE=$(echo "$PAIR" | cut -d' ' -f2)
[ "$((SINK + SOURCE))" = 32 ] \
    || fail "the two chests hold $((SINK + SOURCE)) cobblestone between them (source $SOURCE, sink $SINK), expected 32: an item was lost or duplicated"
[ "$SINK" -ge "$C1" ] || fail "the sink holds $SINK after the window, less than the $C1 the window measured"
echo "  insert: ticks $T0..$T1, $((C1 - C0)) items dropped into the labelled chest; the two chests still hold exactly 32 between them ($SOURCE + $SINK)"
if [ "$INSERT_SELFTEST" = 1 ]; then
    echo "(insert selftest: asserting the direction is reversed)"
    [ "$((C1 - C0))" = 0 ] \
        || fail "insert selftest: $((C1 - C0)) items dropped, expected the wrong direction"
fi

# I3 — the direction is pinned both ways: the same geometry and the same fill with an
# *extract* label. It pulls from the labelled (empty) lower chest into the upper one,
# so nothing moves. A port that ignored the flow would drain the upper chest here.
attach_top 22 "$LABEL" extract
fill_at 102 22 minecraft:cobblestone 8
ctl wait 60 >/dev/null
[ "$(count_in 101 22 minecraft:cobblestone)" = 0 ] \
    || fail "an extract label in this geometry filled the labelled chest"
[ "$(count_in 102 22 minecraft:cobblestone)" = 8 ] \
    || fail "an extract label in this geometry moved the upper chest's items"
echo "  extract label, same geometry, same fill: the upper chest still holds 8 and the lower 0"

echo "== K: the fluid labels move a cauldron's contents across the face =="
# A cauldron is the pin's fluid-capability block; its contents are whole levels
# (water's thirds, lava only whole). A label on the top face of the lower cauldron
# joins it and the upper one, exactly as the item cases join two chests.
# K1 - the differential: no label, nothing moves.
set_cauldron "$SX" 101 -24 minecraft:lava_cauldron
set_cauldron "$SX" 102 -24 minecraft:cauldron
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 -24)" = minecraft:cauldron ] \
    || fail "a cauldron pair with no label moved fluid"
[ "$(cauldron_block "$SX" 101 -24)" = minecraft:lava_cauldron ] \
    || fail "the source cauldron lost fluid with no label"
echo "  no label: the upper cauldron stays empty, the lower stays lava"

# K2 - the mB budget: a fresh label moves 100 mB an operation and a cauldron takes
# whole levels only, so nothing crosses; amount 9 (1000 mB) moves the whole lava.
attach_cauldron_top -24 minecraft:lava_cauldron minecraft:cauldron "$FLUID_EXTRACT" fluid_extract
[ "$PER_OP" = 100 ] || fail "a fresh fluid label moves $PER_OP mB an operation, expected 100"
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 -24)" = minecraft:cauldron ] \
    || fail "100 mB filled a cauldron: its levels are whole"
[ "$(cauldron_block "$SX" 101 -24)" = minecraft:lava_cauldron ] \
    || fail "the source lost fluid on a move the destination refused"
label_cmd amount "$SX" 101 -24 up 9
info "$SX" 101 -24 up
[ "$PER_OP" = 1000 ] || fail "amount 9 gives $PER_OP mB, expected 1000"
ctl wait 25 >/dev/null
[ "$(cauldron_block "$SX" 102 -24)" = minecraft:lava_cauldron ] \
    || fail "the whole lava cauldron did not cross the face: $(ctl block "$SX" 102 -24)"
[ "$(cauldron_block "$SX" 101 -24)" = minecraft:cauldron ] \
    || fail "the source did not drain: $(ctl block "$SX" 101 -24)"
if [ "$FLUID_SELFTEST" = 1 ]; then
    echo "(fluid selftest: asserting the destination is still empty)"
    [ "$(cauldron_block "$SX" 102 -24)" = minecraft:cauldron ] \
        || fail "fluid selftest: the destination filled, expected the wrong state"
fi
echo "  amount 9: the whole cauldron crossed the face, the source is empty"

# K3 - the insert label is the opposite rule on the same geometry: it fills the
# block it is stuck to from the one across the face.
attach_cauldron_top -22 minecraft:cauldron minecraft:lava_cauldron "$FLUID_INSERT" fluid_insert
label_cmd amount "$SX" 101 -22 up 9
ctl wait 25 >/dev/null
[ "$(cauldron_block "$SX" 101 -22)" = minecraft:lava_cauldron ] \
    || fail "a fluid insert label did not fill the block it is stuck to"
[ "$(cauldron_block "$SX" 102 -22)" = minecraft:cauldron ] \
    || fail "a fluid insert label did not drain the source across the face"

# K3b - direction pinned: an extract label in the same geometry pulls from the
# (empty) labelled cauldron, so nothing moves; a port that ignored the flow would
# drain the lava above.
attach_cauldron_top -20 minecraft:cauldron minecraft:lava_cauldron "$FLUID_EXTRACT" fluid_extract
label_cmd amount "$SX" 101 -20 up 9
ctl wait 60 >/dev/null
[ "$(cauldron_block "$SX" 102 -20)" = minecraft:lava_cauldron ] \
    || fail "an extract label in this geometry moved the upper cauldron's lava"
[ "$(cauldron_block "$SX" 101 -20)" = minecraft:cauldron ] \
    || fail "an extract label in this geometry filled the lower cauldron"

# K4 - the filter: a whitelist naming water lets no lava through, naming lava does.
# The filter is configured while the source is still empty: once the lava is there
# and the amount is high, an activation between two commands would move it first.
attach_cauldron_top -18 minecraft:cauldron minecraft:cauldron "$FLUID_EXTRACT" fluid_extract
label_cmd amount "$SX" 101 -18 up 9
label_cmd filter "$SX" 101 -18 up whitelist
label_cmd entry "$SX" 101 -18 up 0 minecraft:water
set_cauldron "$SX" 101 -18 minecraft:lava_cauldron
ctl wait 60 >/dev/null
[ "$(cauldron_block "$SX" 102 -18)" = minecraft:cauldron ] \
    || fail "a whitelist naming water let lava through"
label_cmd clear "$SX" 101 -18 up 0
label_cmd entry "$SX" 101 -18 up 0 minecraft:lava
ctl wait 40 >/dev/null
[ "$(cauldron_block "$SX" 102 -18)" = minecraft:lava_cauldron ] \
    || fail "a whitelist naming lava moved nothing"
echo "  whitelist water: nothing moved; whitelist lava: the cauldron filled"

echo "== H: the label survives a save and a relaunch =="
# Case D's source is empty by now; a fresh stack in a second slot gives the same
# label something to move after the world comes back.
fill_source 0 minecraft:cobblestone 64
ctl save >/dev/null
ctl wait 4 >/dev/null
info "$SX" 101 0 up
BEFORE=$(count_in 102 0 minecraft:cobblestone)
ctl quit >/dev/null 2>&1 || true
sleep 2
launch "$WORLD"
ctl command "execute in minecraft:the_end run tp @s $X0.5 101 0.5" >/dev/null
ctl wait 20 >/dev/null
# The chat round trip can lag a freshly relaunched world: ask again until a
# reply is in the log (list is read-only, so repeating it is harmless). Read
# more than one reply's worth: the header comes before its 16-entry page, so a
# 12-line window can miss it once the level has a dozen labels.
LIST=""
for _ in $(seq 1 10); do
    say "transfer_labels list"
    ctl wait 10 >/dev/null
    LIST=$(ctl messages 40 | jq -r '.chat[]' | grep -m1 'transfer labels in this level (page' || true)
    [ -n "$LIST" ] && break
done
echo "  $LIST" >&2
[ -n "$LIST" ] || fail "the relaunched world has no labels: the level attachment did not come back"
info "$SX" 101 0 up
ctl wait 60 >/dev/null
AFTER=$(count_in 102 0 minecraft:cobblestone)
[ "$AFTER" -gt "$BEFORE" ] \
    || fail "the label did not move anything after the relaunch ($BEFORE -> $AFTER)"
echo "  after the relaunch: $BEFORE -> $AFTER moved by the same label"
# The insert label's flow is part of the saved record: it must come back as insert,
# not as the default extract label.
info "$SX" 101 24 up
[ "$FLOW" = insert ] \
    || fail "the insert label came back as flow=$FLOW after the relaunch"
echo "  the insert label came back as flow=insert"

echo "== J: every carried recipe crafts in a real crafting table =="
# The two shaped grids and the two shapeless conversions, crafted the way they
# declare, with the output id and count and the ingredient consumption asserted; a
# grid with one wrong key makes nothing. Survival, or a creative player would take
# the result without consuming the grid. `NEGATIVE=1` flips the first count.
ctl command "gamemode survival @a" >/dev/null
ctl wait 6 >/dev/null
ctl command "execute in minecraft:the_end run setblock $X0 101 24 minecraft:crafting_table" >/dev/null
ctl wait 6 >/dev/null
[ "$(block_name "$X0" 101 24)" = "minecraft:crafting_table" ] || fail "no crafting table at $X0,101,24"
python3 "$PORT/tools/craft_labels.py" "$SOCK" "$CTL" "$X0" 101 24 \
    || fail "a carried recipe did not craft as it declares"
echo "  recipes PASS"

echo "PASS: an extract label on a block face moves exactly one item per 20 game ticks into the container across the face, an insert label on the same geometry fills the block it is stuck to at the same rate and loses nothing, a whitelist that does not match moves nothing while a matching one moves, speed 38 gives one item a tick, amount 63 moves 64 in one operation, a regulating entry of 10 never moves more than four at once and stops at 10, a removed label returns its own item without breaking the block, the label's menu opens as a chest screen and its filter grid, whitelist button, kind button and amount/speed upgrade slots edit the label (and the changes stay when it closes), both labels survive a save and a relaunch with their flow, a fluid extract label moves a whole cauldron across the face only when its millibucket budget covers a level while a fluid insert label fills the block it is stuck to and an extract label in the same geometry moves nothing, a fluid tag filter moves a lava cauldron only for a tag the lava is in and a fluid exact-count entry moves exactly one level or nothing, and every carried recipe (extract, insert, the two fluid labels and the four conversions) crafts in a table with its ingredients consumed while a wrong grid makes nothing"
