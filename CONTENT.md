# Transfer Labels for Horizon — content

The carried content of the flat SDK package (mod API `0.2`): the four label items and
the label accessor, their assets, the recipes and the creative tab. Everything here comes from the ATM10 jar of
Transfer Labels 0.1.9 (`com.buuz135.transfer_labels`, MIT, by Buuz135) upgraded to the 26.3
formats; the two shapeless conversion recipes are carried under the names of what they do
(the jar's files are named the opposite of their contents — recorded in `notes.md`).

| Path | What |
|---|---|
| `assets/transfer_labels/items/<label>.json` (5) | the 26.3 item definitions |
| `assets/transfer_labels/models/item/<label>.json` (5) | the plain `item/generated` models |
| `assets/transfer_labels/textures/item/<label>.png` (5) | the jar's MIT textures, byte-identical |
| `assets/transfer_labels/lang/en_us.json` | the item and tab names |
| `data/transfer_labels/horizon/item/<label>.json` (5) | the item declarations (the `minecraft:stick` template, stack 64; the accessor is `minecraft:paper`, stack 1) |
| `data/transfer_labels/horizon/creative_tab/transfer_labels.json` | the one creative tab |
| `data/transfer_labels/recipe/itemstack_extract_transfer_label.json` | shaped: redstone / chest / hopper → 2 extract labels |
| `data/transfer_labels/recipe/itemstack_insert_transfer_label.json` | shaped: hopper / chest / redstone → 2 insert labels |
| `data/transfer_labels/recipe/fluidstack_extract_transfer_label.json` | shaped with a bucket in place of the chest |
| `data/transfer_labels/recipe/fluidstack_insert_transfer_label.json` | the mirrored grid |
| `data/transfer_labels/recipe/{itemstack,fluidstack}_{extract,insert}_label_to_…json` (4) | the shapeless conversions between the two labels of each kind |
| `data/c/tags/item/chests/wooden.json` | the `c:chests/wooden` tag the recipes name, supplied as its vanilla members |

The behaviour (attaching, moving, filtering, the command) is Rust in `src/`; only the items
and their data are here. `tools/craft_labels.py` crafts every carried recipe in a real
crafting table in the e2e and asserts the output and that the ingredients were consumed.
