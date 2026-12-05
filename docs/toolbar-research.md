# A tool bar that scales: research and recommendation

For Roadwright's options strip (`#options` in `app/index.html`, built and driven from `app/src/main.ts`).
Written 2026-12-05. Read-only research; nothing in the repo was changed.

## 1. What is there today

- `#tools` (`role="toolbar"`, `focusgroup="toolbar wrap"`, with a roving-tabindex fallback in main.ts) holds Look V, Road R, Build B, Bulldoze X, then Undo and Redo. Each button shows an icon and a label. Under 560px the labels and `kbd` are visually hidden. The buttons have `title` tooltips.
- `#options` is a `.card` that shows only for Road and Build:
  - `#road-options`: a `role="radiogroup"` of `.choice` labels (a hidden radio, a `.swatch.road`, the text "Street"/"Avenue", and `<kbd>1</kbd>`/`<kbd>2</kbd>`). An `aria-hidden` "Build" span sits first.
  - `#snap`: a text toggle button, "Snap S", with `aria-pressed`.
  - `#build-kinds`: a radiogroup of Homes, Jobs and Fun, each a colour swatch with text. Pressing `B` again moves to the next kind.
  - `#build-models`: filled by main.ts (around line 720) from `catalogue`, one `label.choice` per model with the name and a per-kind number `kbd`. `showModels()` hides the models of other kinds. The catalogue holds 9 models, 3 per kind (`sim/src/catalogue.rs`).
  - `#build-facts`: a line under the strip with the chosen model's facts ("3 people · Garden: happier at home").
- Keys: `NUMBERED = { road: 'road-type' }`. In Build, 1–9 pick a model of the current kind. `choices()`, `chosen()` and `choose()` read and write the radio groups, and `options` listens for `change` to call `showPreview`.
- `#note` is a chip that follows the cursor and shows refusals in red. `#announce` is a `role="status"` live region. `BOTTOM_ROOM = 150` is the strip of the map that the dock covers.
- `plan.md` adds one-way roads (milestone 1), roads from 1+1 to 3+3 and one-way roads with 1–3 lanes, junction tools (lights, stop and yield signs, roundabout), grid and parallel modes, and highways later. Unlocks come at population milestones (10, 25, 50, …).

The problem: each new item adds a text label to the strip, so the strip grows with every unlock.

## 2. How other games handle it

| Game | What it does | Lesson | Source |
|---|---|---|---|
| Cities: Skylines 1 | The Roads menu is split into tabs by size, from small roads on the left to highways on the right. Inside each tab are icon tiles. One-way roads and an upgrade tool sit beside them. Some items stay locked until a milestone. | Category tabs, then a row of icon tiles. Locked items keep their place. | [road tabs guide](https://cities-skylines.pmctactical.org/cs1/roads.php), [dev diary: roads](https://forum.paradoxplaza.com/forum/threads/cities-skylines-dev-diary-1-roads.802639/page-2), [locked by milestone](https://steamcommunity.com/sharedfiles/filedetails/comments/2496900851) |
| Cities: Skylines 2 | Roads come in small, medium, large and highway groups. Each group has two-way, one-way and asymmetric variants. Tool modes (straight, curve, grid, replace) are a separate control from the road type. Unlocks come through milestones and a development tree. A popular mod changes the number of rows in the Roads and Buildings menus, so the menus are fixed-height grids. | Keep "what to build" apart from "how to draw it". Use a grid that can grow by a row. | [road tools](https://paradoxinteractive.com/games/cities-skylines-ii/features/road-tools), [progression](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/game-progression), [TweakUI mod](https://thunderstore.io/c/cities-skylines-ii/p/Cities2Modding/TweakUI/), [roads guide](https://gameplay.tips/guides/cities-skylines-ii-roads-guide.html) |
| Mini Motorways / Mini Metro | Very few tools. Each week you pick an upgrade (motorway, roundabout, traffic light, bridge), and tools are counted stock. | A small, fixed set of icons, where the unlock is an event the player notices. | [Mini Motorways (Wikipedia)](https://en.wikipedia.org/wiki/Mini_Motorways), [Game Informer review](https://www.gameinformer.com/review/mini-motorways/contemplative-commute), [Mini Metro](https://en.wikipedia.org/wiki/Mini_Metro_(video_game)) |
| Islanders | Each round you pick one of two building packs, and the buildings go into a short bottom inventory. | Show only what you have, as big pictorial icons. | [Pocket Gamer review](https://www.pocketgamer.com/islanders-mobile/review) |
| Dorfromantik | A very sparse UI: a tile stack in the corner showing two tiles. | Hide what isn't needed right now. | [80.lv on its minimalist design](https://80.lv/articles/how-dorfromantik-expands-its-cozy-world-through-minimalist-design), [review](https://www.newgamenetwork.com/article/2545/dorfromantik-review) |
| Townscaper | A minimal UI. The build choice is a colour palette strip (unverified detail). | A colour swatch row works when items differ only by colour. | [Wikipedia](https://en.wikipedia.org/wiki/Townscaper) |
| Trains World | A two-column tool picker. Each button shows an icon, a label and a dimmed shortcut. The tooltip (`data-tip`) is the description with the key added, "… (U)". Each mode has its own options bar that wraps. An "advanced" toggle opens extra rows. On narrow screens, level, type and speed move into small popovers. A cursor tag shows info and turns red on errors. A coloured aura marks the current mode. | The closest match to Roadwright: an options bar per tool, popovers for secondary settings on narrow screens, the key in the tooltip, and errors at the cursor. | [anita.garden/trainsworld](https://anita.garden/trainsworld/) (read from its shipped CSS and JS, since a fetch returns only an empty page shell) |
| Factorio | The quickbar is 10 slots per bar, picked with keys 1–0. Shift+1–0 switches between bars. Items you don't have are dimmed with no count. In Friday Facts #267, players split on whether entity info should show always, after a delay, or only with Shift held, so the game made it a setting with its own delay. FFF #318 made tooltips compact and grouped their properties. | Number keys cap a row at 10, so 9–10 items per row is a natural limit. Show unavailable items dimmed in place. Keep tooltips short and uniform. | [Quickbar wiki](https://wiki.factorio.com/Quickbar), [FFF #267](https://cf-www.factorio.com/blog/post/fff-267), [FFF #318](https://updater.factorio.com/blog/post/fff-318) |
| Pocket City (mobile) | A Build button opens categories, then subcategories. Players complain that the menu always reopens at the top level. | Remember the last category and the last item in each. main.ts already does this with `lastModel`. | [iMore review](https://www.imore.com/pocket-city-review) |

On timing, a short essay recommends a 200ms show delay, a 0ms hide delay, and a 300ms "warm" window during which the next tooltip opens with no delay ([master.dev](https://blog.master.dev/tooltips-need-a-delay-and-then-they-need-to-skip-it/)). PatternFly uses a 300ms default ([PatternFly](https://www.patternfly.org/2022.07/components/tooltip/design-guidelines)). Chrome's interest invokers default to 0.5s, which is too slow for a game.

I could not verify the exact contents of the Cities: Skylines tooltips (cost, upkeep, speed, lanes) or how either game draws locked tiles, because the wikis block automated fetching. Those details come from memory and are marked unverified. I also found no published write-up on drawing road icons as top-down tiles with lane arrows.

## 3. Recommendation

### 3.1 Layout

Use three tiers, top to bottom inside `#dock`:

1. **Caption line.** `#build-facts` becomes a general `#caption` for every tool. It always names the chosen item and gives its stat line, for example "Avenue 2+2 · 50 km/h · 4 lanes" or "Cottage · 3 people · Garden: happier at home". This is what lets labels go: the name of what you hold is always on screen, which matters on touch, where there is no hover. Factorio's side panel and Cities: Skylines' info panel serve the same purpose. It replaces `#help` while an item is chosen, or sits on a line just above it.
2. **The options card (`#options`)** becomes two rows:
   - **Category tabs.** A small icon row (a radiogroup), shown only when a tool has more than one category.
     - Road: Two-way, One-way, Highway.
     - Build: Homes, Jobs, Fun. This is today's `#build-kinds` with icons instead of words, and `B` still cycles through them.
     - Junction (a new top-level tool when signs arrive): Lights, Signs, Roundabout. Or skip the tabs and use a single row of 4–5 items.
   - **Item row.** Icon-only tiles, at most 9 per row so keys 1–9 cover the row (the Factorio rule). On the right, after a `role="separator"`, come the **mode toggles** as monochrome icons: Snap, and later Straight, Curve, Grid and Parallel. They are kept apart from the items, as in Cities: Skylines 2.
3. **`#tools`.** It stays as it is. Look, Road, Build, Bulldoze, a future Junction tool, Undo and Redo make only 6–7 buttons, so labels still fit on wide screens and already collapse below 560px.

Suggested contents per category, with stable slots:
- Two-way: Street 1+1 (30), Avenue 1+1 (50), Avenue 2+2, Avenue 3+3.
- One-way: 1, 2 and 3 lanes.
- Highway: 2 and 3 lanes, plus a ramp.
- Each kind of building has 3 models today and room for 9.

**Drawer or flyout.** Add one only when a category goes past about 9 items, or for rare variants such as asymmetric roads and lane drops. The last tile is then a "More…" button: `popovertarget`, `aria-haspopup`, `aria-expanded`, and a `popover="auto"` grid anchored above it. Picking an item from the flyout puts it into a "recent" slot on the row. Don't add this until a category actually overflows. With the plan as written, no category needs it.

**Phone width.** The rows hold `--target` tiles, 2.75rem (44px) with a coarse pointer. At 360px, after the 16px gutters, about 6 tiles fit per row. Let the item row scroll sideways (`overflow-x: auto; scrollbar-width: none; scroll-snap-type: x proximity`) with an edge fade from `mask-image`, as the Modern Web Guidance toolbar guide recommends for mobile. Don't let it wrap, because wrapping grows the dock into the map. Mode toggles move to the end of the scroll, or behind one "⋯" popover, the way Trains World does it. Recheck `BOTTOM_ROOM` once the strip is two rows high.

### 3.2 Tooltip

- **One shared tooltip element**, `<div id="tip" role="tooltip" popover="manual">`, placed outside the toolbars and driven by about 80 lines of TypeScript. Interest invokers aren't usable yet:
  - `interestfor` works only on `<button>` and `<a>`, and the choices are radio `<label>`s.
  - Interest invokers ship only in Chrome and Edge 149+. `popover="hint"` has no Safari support. Anchor positioning is missing in Firefox.

  A small script gives the same behaviour in every browser. It can switch to `interestfor` and `interest-delay` later, without changing anything visible.
- **Timing:**
  - Show 250ms after `pointerenter` or keyboard `focus` on a tile (between the 200ms of master.dev and the 300ms of PatternFly).
  - While a tooltip is open, or for 300ms after one closes, the next tile's tooltip opens at once with no fade (the "warm" window).
  - Hide after about 80ms on `pointerleave`, or at once when the pointer reaches the canvas, on `pointerdown` on the map, on `Escape`, or when the tool changes. It must stay open while the pointer moves onto the tooltip itself (WCAG 1.4.13: hoverable, dismissible, persistent).
  - Respect `prefers-reduced-motion` and skip the fade there.
- **Content.** At most 3 short lines, about 36 characters wide, in this order:
  1. **Name** and the key as `<kbd>`: "Avenue 2+2 [3]".
  2. **Stat line:**
     - Roads: speed and lanes, "50 km/h · 2+2 lanes".
     - One-way roads: "One-way · 2 lanes".
     - Buildings: `facts[0]` and the main bonus, from `catalogue`.
     - Junction tools: what they do, "Stops traffic in turn".
     - Modes: "On · S".
  3. **Lock reason**, only when locked, with a padlock: "Unlocks at 25 people (now 18)".
- **Placement.** Anchor the tooltip above the hovered tile (`position-area: block-start`), centred, and clamped to the viewport (`position-try-fallbacks: flip-inline` style shifting, or a JS clamp where anchor positioning is missing). It must never sit along the row, where it would cover the next tile and swallow its click (the toolbar guide makes this rule mandatory). While the pointer is on the dock, it is not working on the map, so covering the band of map just above the dock is fine. The tooltip closes the moment the pointer goes back to the map, and while it is open the cursor `#note` chip is hidden, so the two never show together.

### 3.3 Icon style

Draw everything as 32×32 tiles inside a 44px button, with the 2px ink outline and paper colours already used by `.card` and `.swatch`. There are two visual families: coloured "things you place", and monochrome `currentColor` line icons for modes and the top-level tools.

- **Roads** are top-down tiles of a road running from the bottom of the tile to the top, drawn by one function, `roadIcon({ lanes, oneWay, highway, colour })`, as inline SVG:
  - The asphalt fills the tile in proportion to its width, so 1+1 is narrow and 3+3 is nearly full.
  - The asphalt uses the road's real colour on the map (street `#fbf7ec`, avenue `#ffe9a8`), so the icon matches the map.
  - Each lane gets one arrow. Two-way roads have arrows up on the right and down on the left (right-hand traffic, which matches "priority to the right"). One-way roads have every arrow pointing up.
  - Lane lines are dashed between lanes going the same way, and a solid or double line separates the two directions.
  - Highways get a green verge and a thick central reservation.
  - A tiny speed badge ("30" or "50") sits in a corner only where two roads would otherwise look the same.

  Lane count and arrow direction are the two cues that still read at 24px.
- **Junction tools** are a small crossroads tile, the same grey on every icon, with the device on it: three dots for lights, a red octagon for stop, an inverted triangle for yield, a ring with arrows for the roundabout.
- **Buildings** use the same drawing as on the map (buildings.ts, Pixi), so the icon is the thing you'll see. Render each model once, for example with `app.renderer.extract` to a canvas and then a data URL, or with a matching SVG.
  - Each shows a 3/4 or top-down silhouette with one signature feature: the cottage's garden, the terrace's row of doors, the flats' height, the workshop, the factory's chimney and sawtooth roof, the offices' glass grid, the park's tree, the café's umbrella, the sports ground's pitch lines.
  - A stripe at the tile's base in the kind's colour (`--homes`, `--work`, `--leisure`) tells the kinds apart.
  - Relative footprint size gives scale.
- **Category tabs** use a representative icon: a two-way tile, a one-way tile, a highway tile, a house, a factory, a tree.
- **Locked tiles** stay in their slot. Desaturate them (`filter: grayscale(1)` with `opacity: .45`), add a padlock badge in the corner and a small milestone number ("25"). Keeping the slot means the keys and the player's muscle memory never shift, which is the Factorio and Cities: Skylines approach. When a tile unlocks, give it a brief pop and announce it in `#announce` ("Avenue 2+2 unlocked").
- **Forced colours:** keep `forced-color-adjust: none` on the pictorial icons, as `.swatch` already does, and draw borders rather than relying on fills.

### 3.4 Accessibility and touch

- **Keep native radios** for every choice group: road type, category, building kind and model. They give one tab stop per group, arrow keys, and Space for free, plus the `change` events that `choices()`, `chosen()`, `choose()` and `showPreview` already rely on. Keep `role="radiogroup"` and the `aria-label` on each group ("Kind of road", "Building").
- **Accessible name.** Keep the visible text in the label, but wrap it in `<span class="visually-hidden">Avenue 2+2</span>`. The name then stays the plain item name, and no `aria-label` is needed.
- **Description.** Give each `<input>` an `aria-describedby` pointing at a hidden `<span id="desc-…">` holding the stat line and lock reason. A hidden element is a valid target. The visible `#tip` copies that same text. Don't set `aria-describedby` to `#tip` itself, because its content changes from tile to tile. Leave out the key, which `aria-keyshortcuts` on the input carries ("3").
- **Locked items** get a native `disabled` on the radio, so arrow keys skip them and they can't be chosen. Screen reader users learn about them in two ways:
  - The group's description lists what is still locked: "Locked: Avenue 3+3 at 50 people".
  - Pressing a number key for a locked slot shows the tooltip with the reason, the `#note` chip in its refused style, and writes the reason to `#announce`. This is better than `aria-disabled` on a radio, where an arrow key would check the radio and the script would have to undo it.
- **Toggles** (`#snap` and future modes) stay `<button aria-pressed>`. They become icon-only with an `aria-label` and `aria-keyshortcuts`, and use the shared tooltip.
- **Focus.** The tooltip also opens on keyboard focus after the same delay. It never takes focus and never covers the focused tile. Keep the `:focus-visible` outline.
- **Touch** (`pointerType === 'touch'`):
  - A tap selects, and the `#caption` line shows what was chosen, so no tooltip is needed.
  - A long-press of about 450ms shows the tooltip without selecting. Cancel it if the finger moves more than about 8px, and hide the tooltip when the finger lifts. Add `-webkit-touch-callout: none` on the tiles so iOS shows no callout. `user-select: none` is already set.
  - A tap on a locked tile shows the tooltip with the reason for about 2s, since it can't select.
  - Targets stay at `--target` (2.75rem with a coarse pointer).
- **Reduced motion and forced colours:** keep the existing media queries, and give `#tip` a real border so it stays visible in forced-colours mode.

### 3.5 Keep and change, by element

**Keep**
- `#dock` with its column layout, the `.card` look, `.choice` with `:has(:checked)` for the chosen state, `--target` sizing, and the forced-colours rules.
- The radio groups and the helpers `choices()`, `chosen()`, `choose()` and `modelsOfKind()`, plus `lastModel` (remembering the last item per category, which fixes the Pocket City complaint).
- The `NUMBERED` and 1–9 key handling, `B` to cycle kinds, `TOOL_KEYS`, and `aria-keyshortcuts`.
- `#tools` as a `role="toolbar"` with `focusgroup` and the roving-tabindex fallback, and its labels that hide below 560px.
- `#note` (extend it with the locked reason), `#announce` (use it for unlocks), and the HELP texts.

**Change**
- **`#road-options`:**
  - Becomes a category radiogroup (`name="road-cat"`) plus an item radiogroup (`name="road-type"`), filled from a road catalogue that the sim exports the way `readCatalogue()` exports buildings: name, lanes each way, one-way, speed, unlock population.
  - Drop the two hand-written labels and the `aria-hidden` "Build" span.
  - `NUMBERED.road` keeps working, scoped to the visible category.
- **`#build-kinds`:** swatch and text become icon tiles with visually-hidden text. Drop the "Build" span and the trailing `<kbd>B</kbd>`, which moves into the tab tooltips.
- **`#build-models`** (the builder in main.ts around line 720):
  - Adds an icon, a visually-hidden name, `aria-describedby` and a description span, and a locked state (`disabled` plus a badge).
  - Drops the visible `kbd`. The key shows in the tooltip, and optionally as a tiny corner digit on desktop only (`@media (hover: hover)`).
- **`#build-facts`:** generalise it into `#caption` for roads, buildings and junctions.
- **`#snap`:** an icon-only toggle in a mode group behind a separator.
- **New `#tip`:** the shared tooltip popover and a small `tooltip.ts` module with the show, warm and hide logic, long-press, anchoring and clamping. Attach it to `#options` and `#tools`. The `title` attributes on `#tools` buttons are then removed so the native tooltip doesn't appear twice.
- **New unlock state:** read from the sim's population and milestones. One `refreshLocks()` sets `disabled`, the description texts and the badges, and announces new unlocks.
- **Later:** a "More…" flyout per item row, built only when a category goes past 9 items.
- **Recheck `BOTTOM_ROOM`** with the two-row strip.

## 4. Web platform notes

These are from Modern Web Guidance (guides: `interest-triggered-tooltips`, `toolbar`, `position-aware-tooltips`, `viewport-aware-dropdowns`, `icons`), checked in late 2026.

- **Popover API:** Baseline since January 2025. It's safe to use for `#tip` (as `manual`) and for a future flyout (as `auto`, which gives light dismiss and `Escape` for free).
- **`popover="hint"`:** Chrome, Edge and Firefox only, with no Safari. Without support it behaves like `manual`. That's another reason to drive `#tip` as `manual` from script.
- **Interest invokers (`interestfor`, `interest-delay`):** Chrome and Edge 149+ only, and only on buttons and links. The guide says not to polyfill them in a toolbar; keep `title` as the baseline there. A custom script tooltip is the better trade for a game that needs a fast, uniform tooltip on radio labels.
- **CSS anchor positioning:** Chrome, Edge and Safari 27, with no Firefox. Gate `inset: auto` and `position-area` inside `@supports (position-area: block-start)`. Elsewhere, position `#tip` from `getBoundingClientRect()` in the same script. Don't wrap rules in `@supports` if the oddbird polyfill is ever used instead.
- **Placement rule (toolbar guide, mandatory):** a tooltip on a horizontal toolbar opens across the row's axis, never along it, or it covers the neighbour and swallows its click.
- **Warm switching:** with native interest invokers it's `.row:has([interestfor]:interest-source) [interestfor] { interest-delay-start: 0s }`. The script version uses a `warmUntil` timestamp.
- **ARIA rules from the guide:**
  - Don't repeat the name as a description.
  - Use `aria-describedby` for a hint on a control that does something else when activated, and never `aria-expanded` there.
  - Don't move focus into the tooltip, add `aria-haspopup`, or put a live region on the tooltip.
- **WCAG 1.4.13:** the tooltip must be dismissible with `Escape`, hoverable, and persistent.
- **WCAG 2.4.11:** a tooltip must not obscure the focused control.
