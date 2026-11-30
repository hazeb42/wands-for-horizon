# Wands for Horizon

[Version française](README.fr.md)

## What the mod does

A mod for [Horizon](https://playhorizon.dev), Minecraft 26.3 rewritten in Rust. It adds five wands. A right click on a
face extends the surface you are looking at by one layer of blocks; a left click removes that layer. A preview shows
what will happen, seven lock modes choose the directions the layer follows, and a key undoes your last uses.

| Wand | Item id | Blocks per use | Durability | Enchantability | Anvil repair |
|---|---|---|---|---|---|
| Stone Wand | `wands_for_horizon:stone_wand` | 9 | 131 | 5 | any stone tool material |
| Iron Wand | `wands_for_horizon:iron_wand` | 27 | 250 | 14 | iron ingot |
| Diamond Wand | `wands_for_horizon:diamond_wand` | 81 | 1561 | 10 | diamond |
| Netherite Wand | `wands_for_horizon:netherite_wand` | 243 | 2031 | 15 | netherite ingot |
| Unbreakable Wand | `wands_for_horizon:unbreakable_wand` | up to 4096 | never wears | not enchantable | none |

Wands do not stack. The Netherite Wand survives fire and lava. The text is in English and French, following the game's
language; other languages show English.

**Install:** put `wands_for_horizon.hmod` in the `horizon-mods/` folder of your instance (or drop it on the launcher
window), then turn the mod on in Options > Mods. The server and the players both need it.
Tested with Horizon `nightly-2026-11-22-f1bb66f`.

### Placing

- The wand places the block in your off hand if it is one it supports, otherwise a copy of the block you are looking at.
  In survival, if you aim at grass, mycelium or podzol and do not have that block, it uses dirt.
- Blocks are taken from your main inventory, your hotbar, bundles, shulker boxes, then your off hand. Each block costs
  1 item (2 for a double slab) and 1 durability. Creative mode costs nothing.
- Supported blocks: simple full blocks (stone, planks, glass, wool and the like), slabs, stairs, logs and pillars, leaves, grass blocks, and vanilla fences, glass panes,
  bars and walls.
- A wand never breaks from use: at 1 durability it stops and shows "Wand worn out" until you repair it.
- A chest, a door or a lever keeps its own right click action. Sneak to use the wand instead. A wand in the off hand
  does nothing.

### Breaking

- The wand breaks supported blocks and ores that the vanilla tools of its material can harvest (the Unbreakable Wand
  counts as netherite). On anything else, a left click acts like an empty hand: slow mining in survival, the usual
  instant break in creative mode.
- A supported block drops itself (2 slabs for a double slab), as with Silk Touch. An ore gives the drops and XP of an
  unenchanted pickaxe of the wand's material. Items go to your inventory; what does not fit lands at your feet. In
  creative mode, breaking gives no drops and costs no durability.
- Budding amethyst, reinforced deepslate, infested blocks and any block with a block entity (chests, furnaces and so
  on) are never broken by the wand.

### Undo

Undo reverses your last use, up to 10 uses. Undoing a placement removes the blocks that are still there and gives back
what they cost. Undoing a break puts the blocks back and takes back the items; a block you can no longer pay for stays
empty, and ores are never put back. Durability is not given back. The history is cleared when you disconnect or the
server stops, and you can only undo in the dimension where the use happened.

### The seven modes

A mode allows some directions. The layer follows the allowed directions that lie on the face you aim at; if there is
none, the wand does nothing on that face.

| Mode | On a floor or ceiling | Wall facing east or west | Wall facing north or south |
|---|---|---|---|
| North-South | north-south line | row | nothing |
| North-South + vertical | north-south line | whole wall | column |
| East-West | east-west line | nothing | row |
| East-West + vertical | east-west line | column | whole wall |
| Horizontal | nothing | row | row |
| Vertical | nothing | column | column |
| No lock | whole surface | whole wall | whole wall |

You start in "No lock". The mode belongs to you, not to the wand, and lasts until you close the game.

## Controls

| Action | Effect |
|---|---|
| Right click on a face, wand in main hand | Place a layer |
| Left click on a block, wand in main hand | Break a layer |
| **M** | Next mode |
| Hold **`** (the key above Tab; **²** on AZERTY) and scroll, wand in main hand | Scroll down: next mode. Scroll up: previous mode. |
| **U** | Undo |

The three keys can be changed in Options > Controls, under "Wands for Horizon". The wand's tooltip shows the current
mode, and the keys that change mode and undo (not the wheel key).

The default wheel key is also the default key of [Mine for Horizon](https://github.com/hazeb42/mine-for-horizon). With a
wand in your main hand, Mine for Horizon does nothing, so the key belongs to the wand.

## Recipes

All five wands use the same shape at the crafting table (the mirrored shape works too):

```
. . X      X = the material below
. | .      | = stick
| . R      R = redstone dust
```

| Wand | `X` |
|---|---|
| Stone | any stone tool material (`#minecraft:stone_tool_materials`) |
| Iron | iron ingot |
| Diamond | diamond |
| Netherite | netherite ingot |
| Unbreakable | nether star |

## What's new compared to the original

- **Undo on U**, in survival too, without duplicating items.
- **Breaking is built into the same wands:** left click removes the layer, limited by what the vanilla tools of the same
  material can harvest.
- **A netherite wand**, 243 blocks per use.
- **Durability:** 1 point per block, with the durability of vanilla tools. Unbreaking and Mending work.
- **Off-hand block:** the block in your off hand is placed instead of a copy of the targeted one.
- **Placing through** water, tall grass and a single layer of snow.
- **Blocks are also taken from shulker boxes and bundles** in your inventory.
- **White outlines** for the blocks a right click places, **red outlines** for the blocks a left click breaks, and a
  line of text under the crosshair.
- **Change mode with the mouse wheel.**
- **Fences, panes, bars and walls connect** as if placed by hand (vanilla blocks).
- **Holding the button does not repeat:** one layer per click.
- **Ores broken by the wand give their normal drops** and XP.

## Known limitations

- **Other mods do not see the wand's changes as normal ones.** Blocks written by the wand do not fire other mods' block
  placement events. Blocks broken by the wand do not reach their block break events either: the wand cancels the left
  click and removes the blocks directly from the world. This includes protection mods that rely on those events.
- **No spawn protection check by the mod.** The mod does no spawn protection check of its own for the layer it places or
  breaks. Spawn protection only concerns dedicated servers, not single player or LAN.
- **Fences, panes, bars and walls:** only vanilla ones are placed or broken. Panes and bars from other mods are not
  recognised as neighbours, and walls from other mods only if they are in the `minecraft:walls` tag. If the game cannot
  tell what a neighbour is (for example a chunk that is not loaded), that cell is not placed and costs nothing.
- **Unsupported blocks:** torches, plants, crops, carpets, snow layers (snow blocks are supported), buttons, levers,
  rails, redstone wire, repeaters, comparators, redstone lamps and pistons (blocks of redstone are supported),
  trapdoors, fence gates, blocks with a block entity and blocks taking up several cells. Redstone ore cannot be placed
  by the wand, but it can be broken like other ores.
- **The preview can differ from the result** near item frames and paintings, and at the world border. The server decides.
  Just after you take a new full block in your off hand, the text shows only the mode for a tick or two, with no
  outline; a right click during that time is decided by the server.
- **Diagnostic messages** only appear in a native build. The distributed `.hmod` is WebAssembly and prints none.
- **Worlds that used an earlier build of this mod under the id `builderswand`** show "missing mods" when you open them,
  and the old `builderswand` items disappear. They are not converted.

## Verify your download

Releases are signed with [minisign](https://jedisct1.github.io/minisign/). With the `.hmod` and its `.minisig` file in the same folder:

```
minisign -Vm wands_for_horizon.hmod -P RWTudkCfz2gZmKGAbpXjbpYoVR/kjOHX8iWDoIXD+nQJVbgt1+VYhQl/
```

## Build and test

You need:

- Rust 1.99.1 with the `rust-src` component (used by the WebAssembly build);
- Python 3.11 or later;
- `cargo-horizon-mod`, Horizon's mod tool, in your `PATH` (or its path in `CARGO_HORIZON_MOD`). Install it by following
  [Horizon's official modding guide](https://playhorizon.dev/docs/make-a-mod).

**The Horizon SDK:** the mod is built against Horizon SDK revision
`f00125f61f794aaa3d4e950d301f353b35b6ee3d` (19 November 2026), named in `[native]` of `mod/horizon-mod.toml`.
`cargo-horizon-mod` fetches it into a `.horizon/` folder the first time it runs. If the download fails and you already
have a copy of that SDK's `.horizon/` folder, put it in `mod/.horizon` (ignored by git): both scripts copy it into
their working folder.

- `tools/check.sh` checks that the mod compiles for the host and for WebAssembly, without running it.
- `tools/hmod.sh` builds `dist/wands_for_horizon.hmod`.
- `cargo test --manifest-path tests/engine/Cargo.toml` runs the engine tests, without the game.

**In-game tests** (Linux). They need the nightly `nightly-2026-11-22-f1bb66f` installed by the Horizon launcher, and
the `horizon-graphics.txt` file the game keeps in `~/.local/share/horizon/`. The scripts run a copy of that version
(about 1 GB) in the folder named by `E2E_HOME`, with a hidden window; your game data is only read.

```
export E2E_HOME="$PWD/target/e2e"
mkdir -p "$E2E_HOME"
tools/test_instance.sh build
tools/test_instance.sh play
python3 tools/e2e.py            # or: python3 tools/e2e.py <scenario names>
tools/test_instance.sh stop
```

- Each scenario prints `name ok`, `name FAIL: …` or `name SKIP: …`.
- The compatibility scenarios run only if the game was started with `E2E_MINE=<path to mine_for_horizon.hmod>`.
- One scenario compares screenshots and needs Pillow. Preview scenarios also write screenshots to `$E2E_HOME/shots/`,
  to be checked by eye.
- If you reuse a test folder whose world was made with other mods or older mod ids, the game stops on "missing mods":
  delete `$E2E_HOME/saves/arene`.

The code lives in `mod/src/`: `engine.rs` (layers, modes, payment, connections and undo, independent of the game),
`view.rs` (the world and the inventory), `server.rs` (placing, breaking, undo), `client.rs` (keys, preview, tooltip),
`net.rs` (messages) and `lib.rs` (hooks). It only uses Horizon's public API. Code comments are in French.

## Credits and licence

Inspired by Better Builder's Wands by Portablejim. No code or image from it is used.

Released under the [MIT licence](LICENSE).
