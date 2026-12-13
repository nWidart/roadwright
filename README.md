# Roadwright

**Build the roads. Watch the rush hour. Outsmart the traffic.**

[**Play Roadwright in your browser →**](https://nwidart.github.io/roadwright/) *(no install — runs locally in Rust + WebAssembly)*

![A growing city in Roadwright with motorway interchanges, neighbourhoods, and live traffic](docs/screenshots/city.png)

Every car in Roadwright is a real person with a home, a job, a daily schedule, and a memory of the streets. Open a new bypass and drivers slowly discover it and change their habits. Let a junction back up and residents write you letters pointing straight to the bottleneck ruining their morning drive.

Start with a quiet riverside hamlet and grow it into a city of thousands.

## Why play

- **Drivers who remember:** Follow any car to see its home, workplace, and usual route.
- **Road tools built to feel good:** Draw curves, grids, parallel streets, slip lanes, bridges, and one-click roundabouts or motorway interchanges (diamond, cloverleaf, partial cloverleaf, trumpet). Reshape roads and junctions in place with full undo.
- **Real junction control:** Wire lane-to-lane turns, place yield and stop signs, and tune traffic light phases with live queue and green-time readings.
- **Map tooltips:** With Look, hover or hold a finger on a building, road or junction. Choose an overlay to read the delay on a lane, the noise penalty at a home or the supply at a factory. Turn tooltips off in Settings → General.
- **A living town:** Balance homes, shops, offices, farms, mines, and factories. Keep freight moving, keep noisy highways away from homes, and spot jams with eight live overlays.

Open **Road** to see the speed, lanes and height of the road you’re drawing. On small screens, swipe along the toolbar or the **Build** cards to see more choices. Tap **+** beside the city level to see the goals.

When you build or move a building, the preview estimates its satisfaction at the new site. Solid red circles show air pollution from nearby buildings. Dashed purple circles show noise. A number beside a cause shows how many points it costs. Homes also hear busy roads. The score can change as people take jobs, traffic builds up and deliveries arrive.

In the traffic light editor, select a lane light to change it between green and red. You can also Tab to a light and press Enter or Space.

Choose **Road → One-way → Slip road** with **Snap** on and point at the centre of a four-way roundabout. Click to build all the missing turns together. They line up with any slip roads already there. Undo removes just the new ones.

Choose **Copy** and drag a box or click two corners. The panel counts whole road segments and building plots inside. Uncheck **Buildings** for roads only. Choose **Copy** or **Cut**, then click to paste as often as you like. Press Esc to finish. Ctrl/Cmd+C, X and V also work. Starting with C or X copies or cuts as soon as the box is complete.

The clipboard lasts for the current town session. Paste uses the road budget and building cards. Leave space around copied roads and connect them afterwards. A building without its copied road needs a street nearby. Cut removes the originals immediately. Residents leave when buildings come down, and undo restores the buildings empty.

Open **Overlays** to switch layers in one click. Pick a colour in the key to isolate matching lanes, roads, buildings or freight links. **Find next** moves the camera to each match. Close the menu to keep the key, or choose **Off** to clear the map.

Open **Statistics** from Overlays or the town summary to compare six charts in a large, centred window. Move the slider or point at a chart to read all six values at the same time. The game pauses while you look. Readings are taken every 30 game minutes and cover up to one day since you opened the town.

### Playing on a phone

- In **Look**, drag to move and pinch to zoom. Tap the button between **−** and **+** to fit the town on screen. Two fingers move the map even while drawing.
- Tap **Road** and tap each end of a street, or drag to draw one stretch. **Back** ends the road. Tap it again to return to Look. Swipe the bottom bar for more tools, Undo and Redo.
- **Road** opens with **Aim** on. Tap a spot or slide the map. The target moves to the actual start and says **Snaps to road**, **Snaps to junction** or **No connection**. A dashed guide alone does not connect roads. Tap **Start**, aim at the other end, check the price and tap **Build**. **Back** cancels the start or ends the road. Turn Aim off to draw directly.
- For precise placement with other tools, tap **Aim**, adjust the target and tap **Place**. **Options** opens the choices. On short screens the choices start folded.
- To install from [Chrome on iPhone or iPad](https://support.google.com/chrome/answer/9658361?co=GENIE.Platform%3DiOS&hl=en), open the main menu, tap **Share → Add to Home Screen → Add**. Open the installed game online once and wait for **Ready to play offline**. If your town is in another browser, use **Menu → Export** there and **Load game → Import file** here.
- To update, use **Menu → Save and return to main menu** while online. The build number is below Settings. Tap **Check for updates**, then **Load update** when it appears. An update downloads in the background without closing a town. If a download fails, the last complete version stays available.
- If startup stalls or was interrupted, choose **Try 2D** to open the same town with simpler graphics.

### Parking

A parked car stands for one person inside, including people who walked or took the bus. When the bays fill up, check the building panel or hover in Look to see how many people are there now. Full lots never turn people away. Delivery vans and trucks pull in separately and stay briefly to unload.

### Short trips on foot

From level 2, residents can walk up to 300 metres to work, shops or home along connected streets at ground level with a speed limit of 50 km/h or less. They can walk either way along a one-way street. The distance includes the walk to and from each door. A walk takes time and counts as a trip when the resident arrives. It does not add a car to the traffic score.

### Town accounts

A new town starts with **$3,000**. Open the town overview and expand **Town accounts** to compare today with yesterday. Road spending includes refunds. The midnight payment includes $80 for the town, $4 per worker on time for the first 50, $1 for each additional worker on time and any tolls. Deliveries earn $3 on arrival. Answering a letter earns $150.

Open **City finances** in the overview for seven daily statements. Switch between the operating result and cash change, then select a day to see the breakdown. Operating results exclude construction, bus purchases, level rewards, letters and repair relief. The daily forecast combines current roads, taxes and bus schedules with average variable earnings from recent days. It excludes the first short day and days that ended in free build. Until a full day is recorded, variable earnings count as zero. The seven-day projection assumes conditions stay the same.

At midnight, each four residents pay $1 in residential tax. Each filled job at a shop pays $1 in commercial tax if every product has a recent delivery. Empty shops and missing products reduce revenue. Offices and industry contribute through commuter and delivery income.

Road upkeep follows replacement value, including extra lanes, bridges and bus paint. The first $500 is free. The next $30,000 costs 2% daily, then additional roads cost 1% daily. The preview estimates the change in the bill. If the bill would leave less than $80 for repairs, relief covers the difference. Free build skips both income and upkeep at midnight.

Level rewards pay $30 for each of the first 20 new jobs and $10 per job for the next 60, up to $1,200. The 29 jobs at level 6 earn $690. Buildings and map tiles still come with the reward. A fresh console playtest starts with the normal opening balance. Loading, copying or importing an existing save keeps its money and counts existing buses as already paid for. Older saves keep the current and previous accounts they recorded. The first detailed statement appears at the next midnight.

### Running buses

Choose **Road → Curve** and a town road with two or more lanes in each direction you want to reserve. **Bus lane →** follows the drawing direction. **Both ways** reserves both kerbs. Arrows mark the direction and bars show where the paint starts and ends.

To widen part of a street, choose **Road → Add lane → Bus**. Click beside the road where the extra lane should start. Move along that side to preview the direction, length and total cost, then click to build. The price includes widening and $0.10 per metre for markings. Leave gaps between stretches or start inside an existing bus lane to extend it. A one-way street gets the lane on the right. Choose **Normal** to add a general traffic lane.

To reserve a lane without widening the street, choose **Road → Bus lane**. Click one side for a whole segment or drag along connected segments. The first side sets the direction, even if you drag backwards. Drag back to shorten the preview or press Escape to cancel. Check the price before releasing. Paint costs $0.10 per metre per direction. Start on a bus lane to reopen it for a partial refund. This keeps the width of the street. Undo takes back the whole edit, including any widening. Highways and roundabouts cannot have bus lanes.

A blue sign marks the entrance. Look for BUS on the road and a broad dashed line. Place a stop on the extra lane to put its shelter beside it where there is room. Buses favour bus lanes on routes of similar length, merge back before the lane ends and pull off to board at stops. Cars and freight use the remaining lanes, turn from the next available lane and yield when crossing a bus lane for a driveway. Drivers already in a newly reserved lane can merge out or finish their stretch. Manual arrows and connections still apply.

Open **Overlays → Bus demand**, or choose **Bus demand** while drawing a line. Circles mark homes and squares mark jobs. Larger markers represent more workers. Each colour shows the most common type of access or travel at that marker. Pick a colour to include only those workers. Zoom in to see individual buildings.

**Estimated reach** shows whether workers can travel between home and work using active stops within 100 metres at each end. Select **No link** and **Find next** to see one gap at a time, busiest first. Each arrow connects a real home and job. The count includes workers with nearby homes and nearby jobs. The arrow shows the connection, regardless of the road layout. **Commuting now** counts people walking, driving or riding a bus to or from work. It excludes people waiting at a stop. Use **Look** on a building to compare its coverage and current trips.

Choose **Buses** or press **Y**. Open **Bus stops** to place and name stops before drawing a route. Choose **Start here** to begin at the selected stop. You can also create stops as you draw a line. Stops placed in **Bus stops** stay in town until you remove them. New stops in a draft appear when you save the line.

In 3D the preview shows which side of the street will get the shelter. It can shift along the kerb to clear driveways. Up to six waiting passengers appear at the bench. Use **Look** on the shelter to see the full queue, or click its roof to manage the stop.

Hover over a shelter to see the next bus, direction, occupied seats and queue. Click for a live timetable in each direction and the number waiting for each destination. Arrival times are estimates based on where buses are and how traffic is moving.

Click an existing marker to use the same stop on another line. A double ring marks a shared stop. In the **Stops** tab, choose a connecting line to switch to it. Removing a line leaves the stops and other services intact. Only unused stops can be deleted.

Workers can change buses once at a shared stop. They compare both waits, the rides and walking time with direct service, walking or driving. Crossing routes and overlapping walking circles do not create a connection. The preview shows how many workers can reach their jobs using the draft line, including those who need a change. It also shows who gains or loses access across the whole network. If another route still connects someone to work, they keep access. This measures coverage, not how many people will ride. **Transfers** counts people who actually boarded a second bus. The final line gets credit for a completed trip when the rider reaches the door.

Click a street near homes, then a street near work. Each circle reaches 100 metres in a straight line. The preview counts workers whose homes and jobs are near different stops. Hover over another street to check how many could use it. Choose **+** beside a stop to insert another one after it. Press **Esc** or right-click to undo a stop edit.

Choose **Start line** to send buses out and back along the stops in order. A line takes 2–16 stops and 1–6 buses. Each bus has 16 seats. The departure gap is the minimum time between buses leaving stop 1. Long routes and traffic can make the wait longer. Workers weigh the walk, wait and ride against driving or walking the whole way. If the bus takes too long, they walk if they can or try driving.

Open **Buses** again for the **Line manager**. Sort by name, fleet size, passengers on board or people waiting. Pick a line in the list or on the map. Click a shared road again to cycle through its lines. The eye shows only the selected line, and the target fits its whole route on screen. Both controls leave service running.

**Schedule** in Fleet or the line editor lets you run the same number of buses all day or split the day into three, four or five periods. Choose each start hour and set the buses or the gap between them. The last period wraps past midnight. More buses close the gap until the minimum at stop 1 is reached. Zero stops pickups for that period. Riders already aboard finish their trips.

**Match demand** spreads the peak fleet across periods using each period’s busiest hour. The graph shows boardings and missed trips over up to seven game days. With no readings it uses the start and end of shifts in reach. Point at an hour for details. The timetable projects each direction using current road times. Check the shelter for live arrivals.

The line reserves enough buses for its busiest period. Running costs follow scheduled hours. Check the purchase and daily cost before saving. Moving a bus adjusts peak periods. Older towns keep all-day service until you change it.

**Fleet** shows the town’s buses and how many are available. Each new bus costs **$800**. A line uses available buses first. Reduce its size, pause it or delete it to release buses. You can also move the last bus directly to another active line when it is empty. A paused line keeps its requested fleet size. The manager asks before buying replacements on resume.

Each bus in service costs **$60 per full day**. Riders pay **$3** on first boarding. Transfers are free. Public funding adds $3 at drop-off, plus a $6 bonus for reaching the final stop within twice the empty-road driving time plus one town hour. This includes the walk to the first stop and both waits. Five to ten direct trips cover a bus for a day. On a transfer, the first line gets $1 at the interchange and the second gets $2 plus any bonus at the final stop. A missed connection earns nothing for the second line.

**Performance** shows fares, funding, running costs and the operating result for the selected day. Purchases appear separately in Town accounts. A broken route keeps its buses without running costs. When the next dollar of service is unaffordable, the line pauses and releases its buses. Resume it in the manager once you have funds.

Use **Fleet** or **Stops** to find a bus or stop on the map. **Look** on a bus shows its passengers and where they get off. The bus stays visible while boarding, and its inspector stays open when it leaves. A broken route suspends service until you reconnect it or edit the stops.

Choose **Performance** in the line manager or **Bus performance** in Town statistics. The game pauses while you compare the last seven game days. Select a line and click any bar to read all six charts for that day. **Find stop** takes you to a queue, full bus departure or missed connection on the map.

Each boarding counts, including transfers. A completed trip counts once, at the destination door. The car estimate counts completed trips with a driving route that were too far to walk. Average wait covers people who boarded. A dash means there was no reading. A connection is missed when a rider gives up waiting for the second bus.

**Edit line** lets you change its name and colour without interrupting trips. **Copy line** opens a separate draft. **Pause line** withdraws the buses and sends affected workers back to try driving. People already walking from their stop finish the trip. **Resume line** starts buses at stop 1. Older towns keep their routes and departure gaps and get numbered lines automatically.

Try `playtest 5` in the console. Connect the row of homes north of the open field in Millbrook to the street beside the copper factory to the south. Let a shift run. Compare the number of commuters in reach with the riders who actually board.

The game saves lines, passengers, rides in progress and seven days of performance with the town. Older towns keep their lifetime counts and start a fresh daily record when you open them. For interface conventions, see [Roadwright controls](docs/design-system.md).

### Keeping factories supplied

A food factory needs grain from a farm or fish from a fishing harbour. A copper factory needs copper ore, and a steel mill needs iron ore. Small shops can also take grain and fish directly.

Each factory stores up to two loads. A truck has to arrive before its cargo counts. Each shipment that leaves uses one load, so a blocked driveway keeps the materials in stock. When the store fills, suppliers wait for room or serve other customers.

Click a factory with **Look** to check its stock and see what's on the way. Use **Overlays → Logistics** to find suppliers and buyers. Putting them on different sides of town works as long as trucks can reach the factory and finished goods can reach a shop. Older saves start with empty stores and keep deliveries already on the road.

### Supplying shops

Small shops accept any one of grain, fish or food. Medium shops need both food and copper goods. Large shops also need steel. Select a shop with **Look** to see which products have arrived recently and which suppliers it needs.

Each product at a medium or large shop has its own order. A food van and a steel truck can travel to the same shop at once. Each arrival earns the usual delivery payment. Missing or late products each cost an equal share of the shop’s supply score. Earlier saves keep their delivery totals and trucks on the road. They did not record which products had arrived, so the first new delivery of each product establishes its supply.

![Lane delay overlay showing a backup on a motorway off-ramp](docs/screenshots/overlay.png)

## Jump in

- **New town:** Choose **New game** on the [main menu](https://nwidart.github.io/roadwright/) for a random map, a scenario, or the classic [Hamlet](https://nwidart.github.io/roadwright/?map=hamlet). Share any map with `?seed=N`.
- **Scenarios:** Try [**River crossing**](https://nwidart.github.io/roadwright/?scenario=river), [**Freight district**](https://nwidart.github.io/roadwright/?scenario=freight), or [**Morning peak**](https://nwidart.github.io/roadwright/?scenario=peak).
- **Traffic playtests:** In a regular game, press the key to the left of **1** to open the console. Enter `playtest 10` for Cloverbank or `playtest 25` for Millwater, then choose **Start playtest**. Each opens a fresh copy with traffic running and the next batch of buildings ready. Follow a bus through Cloverbank’s curved streets or trace freight between Millwater’s industrial districts via its motorway interchanges.
- **Sandbox & saves:** Choose **Settings → General → Start sandbox** for free roads and every tool unlocked. Regular towns autosave in the browser. Choose **Menu → Save and return to main menu**, then **Continue** to resume or **Load game** to open or import another town. Sandbox saves last only in the current tab.

![A 5,600-resident city with a motorway ring road, cloverleaf interchange, and bottleneck indicators](docs/screenshots/interchange.png)

---

For keyboard play, Tab to the map and pick a tool with its shortcut.
Use the arrows to aim, Shift for fine steps and Enter to place or inspect.
Pan with WASD. Hold Shift to pan twice as fast. Zoom with + and −, and press Esc to cancel. Press ? for Help.
Add a lane with Z. Change shortcuts in **Settings → Keybindings**. Choose
**Editing and cursor** there to change undo, clipboard, drawing modifiers,
map cursor and numbered tool choices. Backspace restores a single default.

## Towns and districts

Open **Overview → Towns & districts → New town**. The game pauses and fits
the roads on screen. Drag a **Small**, **Medium** or **Large** brush (100,
300 or 600 metres across), or use **Box** to drag between opposite corners.
Use **Erase** with any shape, or **Undo stroke** to take back a drag.
Right-drag or choose **Pan** to move around. Use the wheel or + and − to
zoom. The same tools work on the ground in 3D.

Name the town and choose **Save town**. Select a town to draw districts
inside it. Borders follow a 25 m grid. A plot belongs where its centre lies.
Other towns and districts are protected when you paint. Land can stay
unassigned. Changing a border leaves roads, buildings and jobs in place.

Try a **Food market** in one town and a **Craft market** in another.
Districts choose their own speciality. Gold dots mark staffed shops with a
recent delivery of the right goods.

- Food needs food deliveries. Small shops can also use grain or fish.
- Crafts need copper goods at a medium or large shop.
- Tools need steel at a large shop.

One day in three, residents of a named town look for a particular market
when choosing an outing. A visit must fit within 12 game hours including
the return journey and leave time for the next shift. A faster connection
can put a new destination within reach. Ordinary shopping still works.
**Across the border** shows current job assignments and shop visits in the
last 24 game hours. A visit counts when a shopper gets in.

When placing homes, check the noise and air pollution forecast. Offices
and shops make noise, and larger shops also affect air quality. When
placing a business, the preview counts homes inside its reach.

## Isometric camera

On this experimental branch, WebGL opens the town in 3D. On Mac, ⌘-click
to turn 45° clockwise or hold ⌘ and drag sideways to rotate and up or down
to tilt. You can also drag with the middle mouse button or Shift + right-drag.
Press **Q** to turn left and **E** to turn right around the centre of the
view, 45° at a time. The curved arrows and comma and period also work.
Choose **3D** to switch to a north-up map and back.

The browser remembers your angle and view choice across towns. If WebGL is
unavailable, the game keeps the top-down map. Zoom in to see individual
vehicles in 3D. Plot and logistics overlays lower the buildings to reveal
the colours and supply lines.

Zoom in for wheel tracks, drains, reflectors and the grain of the road.
Signs face the camera on raised posts. Use the Junction tool to select
a stop or yield sign by its face. [Sidewalks](docs/sidewalks.md) follow
town streets and avenues and stop at slip roads and bridges.
The parked cars, lamps and loading bays are scenery. They use no space
outside the plot and have no effect on trips or construction costs.

The blue ghost shows the building or road you can place. Red means the
site is blocked. A building keeps its design as you try different sites,
place it, move it or copy it. Placing it gives you a new design for the
next building. The ruler stays on the ground under a proposed ramp.
Overlays and tools such as Bulldoze flatten the decks so the markings
line up with the map.

## Sound

Zoom in to hear passing traffic, water and the occasional sound from a nearby building.
The music starts after your first interaction in town. On **Occasional**, the first
piece starts after about a minute. The town gets at least three quiet minutes between
pieces, and the same piece stays out of the rotation for half an hour.

Use **Settings → General → Sound** to balance music, the environment and tool sounds.
Choose **Regular** for shorter breaks, **Continuous** for back-to-back pieces, or **Off** to keep just the town and the tools. Press **M** to mute
everything. Switching tabs pauses the audio.

## Developing locally

Requires Rust (`wasm32-unknown-unknown`), `wasm-bindgen` (matching `wasm/Cargo.toml`), and Node.js.

```sh
cd app
npm install
npm run dev
```

Open `/admin.html` while `npm run dev` is running to tune `tuning/*.json`.

### Layout

- `sim` — Rust traffic, road, driver, and town simulation.
- `wasm` — WebAssembly bindings and undo history.
- `app` — TypeScript, Vite, and PixiJS frontend.
- `tuning` — JSON files for buildings, levels, and freight.
- `app/browser` — Playwright specs and game fixtures.
- `app/test` — Node tests, including the simulation’s WebAssembly bindings.
- `tools` — Browser check launcher and frame-time benchmark.

### Checks

```sh
scripts/check.sh                              # Rust checks, build, replay and unit tests
node scripts/replay.mjs                       # Compare native and WASM saves after building
npm --prefix app test                         # Node and WASM tests after building
(cd app && npx playwright install --no-shell chromium)  # Once per machine
npm --prefix app run smoke                    # Playwright smoke test
(cd app && npx playwright test)                # All browser tests
(cd app && npx playwright test -g "Slip roads") # One test by title
node tools/browser-check.mjs target/browser   # Default gameplay checks
node tools/browser-check.mjs target/browser quick shots
node tools/benchmark.mjs target/benchmark     # Frame-time benchmark on a 5,600-person city
```

After building, run `ROADWRIGHT_SOAK=1 node --test app/test/playtests.test.mjs` to check 50 days in Cloverbank and Millwater. The check samples lane delays every simulation second and checks deliveries, on-time workers, bus use and traffic flow.

Playwright starts a preview of the built game if needed. The default gameplay checks cover the town, day card, letters, short roads, brush and interchanges. `quick` covers the town with less simulation time, short roads and the brush. Add `shots` to save screenshots in the output folder.

To run one group, pass `town`, `desktop`, `library`, `settings`, `scenarios`, `sandbox`, `letters`, `card`, `short`, `brush` or `interchanges` instead of `quick`. The benchmark needs a running preview (`npm --prefix app run preview`). Both commands mute Chromium. Set `PORT` to change the preview port from 4173 or `CHROME` to use a local Chrome executable.

Use `libm` for trigonometry and exponential decay in the simulation. For a direction in radians, use `curve::unit_vector` so every platform rounds the same way. This keeps `glam` free to use the native square root for vector lengths. The replay check compares native and WebAssembly saves after each of 16 demo days and at the start of 32 seeded maps.

After changing Rust panel types, regenerate TypeScript bindings with `cargo test -p sim-wasm write_panel_types -- --ignored`. For headless simulation tools, see `cargo run --release -p sim --example headless`, `levels`, and `jam`.

See [Releases and hosting](docs/hosting.md) for Conventional Commits, publishing a version, native clients and moving towns between devices.
