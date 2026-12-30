# Board Game Inserts for SolidCraft

![Board Game Inserts overview](images/workshop-card.png)

**Make your game box tidy in minutes.** Print card trays that fit your cards with or without sleeves, token trays whose scooped compartments let small pieces slide straight out, and let the box planner split the inside of a game box into trays that fit with room left for the lid. You give sizes only; the plugin works out wells, depths and tray sizes and tells you every number. Built as exact native geometry in clean-room Rust/WebAssembly (`craft:plugin@0.2.0`) for [SolidCraft](https://solidcraft.io/).

**Requires SolidCraft 0.70.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open **[Board Game Inserts on SolidCraft Workshop](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts)** and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-boardgame-inserts
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

All three tools are in the **Board Game Inserts** drop-down of SolidCraft's **Model** tab. Each one makes new bodies to the right of anything already in the design, open side up on `Z = 0`, ready to print without supports.

| Tool | In the Board Game Inserts drop-down | Description |
|---|---|---|
| `boardgame-inserts.card-tray` | **Card Tray** | One or more card wells side by side, sized to a card size and sleeves, as deep as the stack of cards, with finger cut-outs on one or both long sides. |
| `boardgame-inserts.token-tray` | **Token Tray** | Rows × columns of compartments with scooped floors so tokens slide out, with an optional stacking lip or a slide-in lid. |
| `boardgame-inserts.box-planner` | **Box Insert Planner** | Splits the inside of a game box into open trays that fill it, with a gap around each and room left under the lid, and lists every tray's size. |
| `boardgame-inserts.box-panel` | **Live Box Layout Panel** | Opens the docked **Box Layout** panel showing tray dimensions (mm/inches), estimated PLA weight, total footprint, and standard game-box fit (`Small`, `Catan`, `Kallax`). |
| `boardgame-inserts.save-defaults` | **Save Organizer Defaults** | Saves your wall thickness for all trays and the lid clearance for token trays. The other tools start with these values in every design. |

### Card Tray

| Setting | Default | What it does |
|---|---|---|
| Card size | Standard / poker | Standard / poker `63.5 × 88`, bridge `57 × 89`, mini American `41 × 63`, mini Euro `44 × 68`, Euro `59 × 92`, square `70 × 70`, tarot `70 × 120 mm`, or a custom width and length (`20`–`200 mm`). |
| Sleeved cards, sleeve allowance | on, `3 mm` | A sleeve adds the allowance to the card's width and length. |
| Cards per deck, card thickness | `60`, `0` | The well is as deep as the stack: cards × thickness. Thickness `0` uses `0.32 mm` for bare cards and `0.6 mm` for sleeved ones; measure a deck and set your own if it is thicker. |
| Decks side by side | `1` | Up to `8` wells next to each other, sharing their walls. |
| Clearance, wall, floor | `1`, `2`, `1.6 mm` | Clearance is added on every side of the card. |
| Finger cut-out, width | both long sides, `25 mm` | A U-shaped notch through the long walls down to the floor, so you can grip the deck; one side, both sides or none. It must leave at least `10 mm` of the wall. |
| Max tray height | `0` (no limit) | The height your box allows. A stack that would make the tray taller is refused, and the message says how many cards fit. |

The reply gives the card as the well holds it, the card thickness used, the well (width, length, depth), the tray's outer size and, with a max height, `max_cards`.

### Token Tray

| Setting | Default | What it does |
|---|---|---|
| Width, depth, height | `120 × 90 × 25 mm` | The tray's outer size. |
| Columns, rows | `4 × 3` | Up to `10 × 10`; each compartment must stay at least `6 mm` wide, or the message says how many fit. |
| Wall, floor | `2`, `1.2 mm` | Outer walls and dividers share the wall thickness. |
| Scooped floor, scoop radius | front edge, `0` (automatic) | A rounded cove where the floor meets the front wall (or the front and back walls), so pieces slide out with one finger. Automatic picks the compartment depth or half its length, whichever is smaller, up to `25 mm`. |
| Stacking lip, lip height | off, `2 mm` | A raised outer lip on top and a matching recess underneath, so trays of the same size stack. |
| Slide-in lid, lid thickness | off, `2 mm` | Cuts a groove into both side walls and the back wall under a `1.2 mm` rim, lowers the dividers below it and opens the front, and makes the lid as a second body with a grip ridge. A tray has either a lid or a stacking lip. |
| Lid / lip clearance | `0.3 mm` | The play of the lid in its groove (each side and above) and of the stacking recess around the lip. |

The reply gives the outer size, the compartment size and depth, the scoop radius used and, with a lid, the lid's size and groove.

### Box Insert Planner

| Setting | Default | What it does |
|---|---|---|
| Box inside width, depth, height | `290 × 290 × 70 mm` | Measure the box inside, at the bottom. |
| Room left under the lid | `3 mm` | The trays are this much lower than the box, for the rules, boards or a lid that sits inside. |
| Trays across, trays along | `2`, `2` | Equal trays, up to `6` each way. |
| Widths as parts, depths as parts | empty | Optional lists such as `1,1,2`: the trays share the room in these proportions and replace the counts. |
| Gap between trays and to the box | `1 mm` | Left before, between and after the trays. |
| Wall, floor | `1.6`, `1.2 mm` | Each tray needs at least two walls and `10 mm` inside each way. |
| Scooped front edge, scoop radius | off, `0` (automatic) | The token tray's scooped floor, on each tray's front edge. |

The trays are placed as they sit in the box and named by row and column (`Tray A1`, `Tray A2`, …). The reply lists each tray's position, outer and inner size. A split that cannot fit is refused with the reason and, for equal trays, how many fit.

### Good to know

- The tools make new parts; they do not change existing ones. To change a tray, delete it and run the tool again with new values.
- Only sizes go in: no game names or artwork are used or needed.

## In SolidCraft

![Board Game Inserts in SolidCraft](images/in-app.png)

### Live Box Layout Panel

![Board Game Inserts live panel in SolidCraft](images/live-panel.png)

## Previews

| Sleeved card tray, 2 decks (`card-tray`) | Token tray with slide-in lid (`token-tray`) |
|---|---|
| ![Card tray with two sleeved decks and finger cut-outs](images/card-tray.png) | ![3 × 4 token tray with scooped compartments and its lid](images/token-tray-lid.png) |

| Scooped front and back (`token-tray`) | Box planner, widths `1,1,2` and depths `2,1` (`box-planner`) |
|---|---|
| ![2 × 2 token tray scooped on both edges](images/token-tray-both.png) | ![Six trays filling a 290 mm game box](images/box-planner.png) |

## Build & Test

```sh
./build.sh
```

`build.sh` runs the unit tests, builds the component, and runs `solidcraft-cli plugin check` and `solidcraft-cli plugin test boardgame-inserts --require-cases`.

## Works well with

- **[Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts)** — Cut custom-outline pockets for irregular components, dice towers, or hobby tools.
- **[FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit)** — Check bed fit, split oversized trays, and estimate filament cost before printing.
- **[Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export)** — Export every tray of a box with a parts list in one go.

## More plugins by hainlein

All free and open source:

- **Electronics:** [Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures), [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts), [KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import), [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup), [Rack Maker](https://workshop.solidcraft.io/plugin/hainlein/rack-maker), [Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts), [Fan & Airflow](https://github.com/Hainlein4711/solidcraft-fan-airflow)
- **Workshop:** [Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets), [Extrusion Kit](https://workshop.solidcraft.io/plugin/hainlein/extrusion-kit), [Wall Mounts](https://workshop.solidcraft.io/plugin/hainlein/wall-mounts), [Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts), [Workshop Jigs](https://workshop.solidcraft.io/plugin/hainlein/workshop-jigs), [Joinery](https://workshop.solidcraft.io/plugin/hainlein/joinery), [Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter), [Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)
- **3D printing:** [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit), [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts), [Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export), [OpenSCAD Subset Importer](https://workshop.solidcraft.io/plugin/hainlein/openscad-import), [ArcWeave](https://workshop.solidcraft.io/plugin/hainlein/arcweave), [ArcWeave Exporter](https://workshop.solidcraft.io/plugin/hainlein/arcweave-export)
- **Hobby:** [Keyboard Plates](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates), [KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import), [Camera Rig](https://workshop.solidcraft.io/plugin/hainlein/camera-rig), [Astro Mounts](https://workshop.solidcraft.io/plugin/hainlein/astro-mounts), [FPV Parts](https://workshop.solidcraft.io/plugin/hainlein/fpv-parts), [Model Rocketry](https://workshop.solidcraft.io/plugin/hainlein/rocketry), [Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig), [Bike & Vanlife](https://workshop.solidcraft.io/plugin/hainlein/bike-vanlife), [Hydro & Aqua](https://workshop.solidcraft.io/plugin/hainlein/hydro-aqua)

## Feedback

**Tell us which box you organised.** Missing a card size, a tray shape or a setting? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts) or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-boardgame-inserts/issues). Every comment is read and answered.

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Board Game Inserts is free and open-source (`MIT OR Apache-2.0`). If it saves you time, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

Dual-licensed under **MIT OR Apache-2.0** (`LICENSE-MIT`, `LICENSE-APACHE`). `solidcraft-workshop.json` lists `Apache-2.0`. Independent clean-room implementation; card sizes are common published dimensions. Not affiliated with any game publisher or with SolidCraft.
