# Roadwright for iOS

The game opens **River crossing**, a JSON export made by the
web game. Connect the two streets, press Play and watch the town. The app
can also import an existing town from Files. This build has two-way and
one-way roads, divided highways, roundabouts, motorway interchanges,
junction controls, buildings, bus lines, a top-down map and local saves. Google sign-in
adds cloud backups shared with the web game. You can still play offline.

See the [3D camera plan](../docs/ios-3d.md) for the proposed controls,
rendering approach and milestones for exploring and editing in 3D.

For a signed beta, see [Release to TestFlight](release/README.md).

## Build on an Apple silicon Mac

Install Xcode, Bun 1.5 or newer, Rust and the wasm-bindgen version in
[the web crate](../wasm/Cargo.toml). From the repository root run

```sh
rustup target add wasm32-unknown-unknown aarch64-apple-ios aarch64-apple-ios-sim
scripts/ios.sh
open ios/Roadwright.xcodeproj
```

Choose the Roadwright scheme and an iPhone simulator. To try it on an iPhone,
choose a signing team and a development bundle ID in Xcode. The checked-in ID
is for development. Run the script again after changing Rust, tuning or the
web export code. It builds the Swift bindings, example town, building artwork
and arm64 libraries under `target`. Keep them together and out of Git.

After `scripts/ios.sh`, run `scripts/build-ios.sh` to build the full app
without signing. It builds Debug for the simulator and Release for a device,
then checks each bundle for the executable, starting town, artwork and audio.
CI and `scripts/check.sh` on a Mac run both scripts. Neither build needs a
signing team or starts the game.

Simulator runs are silent by default, even when game sound is on in Settings.
For a manual listening session only, set `ROADWRIGHT_AUDIO=1` in the Xcode
Run scheme. On a physical device, use `ROADWRIGHT_AUDIO=0` for silent tests.
Neither override changes saved sound settings. Close the game after testing.

## Try the 3D camera and editing tools

The app starts in 3D by default. Tap **2D** or **3D** to switch views.

For a separate simulator app, run `scripts/ios.sh`, then
`ios/Benchmark/build-orbit.sh river` or
`ios/Benchmark/build-orbit.sh alderhaven`. The script prints the simulator
app path and a fresh bundle ID. Drag the app onto Simulator. River crossing
opens at town scale. Alderhaven starts by a busy street. Only the test
app's copy of the starting town changes.

The 3D view uses the web game's building and vehicle meshes. The build
exports eight designs per building type and stores identical meshes once.
A town's saved design picks a stable variant, so the exact roof and garden
can differ from the browser. Rerun `scripts/ios.sh` after changing the
shared artwork. The terrain, water and street surfaces use Metal shaders.
Parking spaces reflect the people inside each building.

Drag to pan, pinch to zoom, twist to turn or
slide two fingers vertically to tilt. Tap the compass for precise controls,
**Isometric** or **Fit town**. Try these moves both paused and playing.

Open **Roads**, choose **Street** and tap the end of a street by the river.
Pan with two fingers, pinch or twist. The first pin stays on the bank.
Hold over the opposite end to see the magnifier and price. Release to
build. Try **Undo**, **Redo** and **Done** without leaving the same view.
You can also draw a curve with one finger. Putting a second finger down
cancels the unfinished stroke and lets you move the map. Use the compass
slider to tilt while building.

When heights are unlocked, choose **Ground**, **L1** or **L2** for the
next point. Switch to **2D** at any time, even with a street pinned.

Tap a roof, a road or a vehicle in **Play**. Turn the camera with the
card open, switch views, then tap **Follow** on a trip. A deliberate pan,
pinch or turn stops tracking and leaves the card open. Tap empty ground
to close it. Envelopes and hearts open the same letters in either view.

Try **Layers** with the card open. Choose a colour in the legend and tap
**Find next** to visit matching roads, lanes, buildings or links. Check
both **Estimated reach** and **Commuting now** under **Bus demand**.
The camera keeps its heading and tilt as you move between matches.

Try these edits with the camera turned.

- Upgrade a road, reshape a bend or change a lane. At a crossing, check
  the highlighted deck. If the kerb is ambiguous, tap farther along it.
  The cut and traffic brushes cover every level inside the brush.
- Tap a roof to move a building. Turn the map, then hold beside a road
  to check the new entrance. The bulldozer highlights the building or
  road before asking for confirmation.
- Copy a block with the clipboard and preview it across the river.
  Try a block with a raised road to check the deck height.
- Open **Junctions** to edit a highlighted junction. In **Transport**,
  add two stops on ground roads and turn the map to check the route.
- Open **Towns & districts**, paint a border, then turn the map and undo
  the stroke. The planner has its own camera. **Map tiles** uses the
  orientation of the play map.

The view switch and 3D angles are saved on this device for each signed-in
player and separately for guests. Town files still store only the centre
and zoom. If Metal cannot start, the game keeps the overhead view.

## Native app structure

[map-art.mjs](map-art.mjs) bakes the web's flat map into the `MapArt`
folder: ground, road colours, lane paint, trees, buildings, shelters and
vehicles. [Flat map art](../docs/native-handoff.md#flat-map-art) says how to
draw it. [The building exporter](buildings.mjs) bakes the solid shapes of the
3D view into `Orbit.json`. Run `scripts/ios.sh` after changing the web's art.

The overhead map is in [Map](Roadwright/Map):

- [FlatArt](Roadwright/Map/FlatArt.swift) reads the baked art.
- [FlatScene](Roadwright/Map/FlatScene.swift) holds what stands where in one
  state of the town, from the scenery that Rust works out.
- [FlatPainter](Roadwright/Map/FlatPainter.swift) paints a scene, or one
  building or road of it. The picker, placement and removal use it too.
- [FlatMapView](Roadwright/Map/FlatMapView.swift) keeps the ground as square
  pictures, which other threads paint. A pan or pinch only moves and
  stretches them. Once the fingers rest, the view is painted at the new
  zoom. An edit repaints only the squares that it changes.
- [FlatSheets](Roadwright/Map/FlatSheets.swift) says which squares to paint
  and to keep: the view and one square around it, and the whole town at one
  modest sharpness. A square takes a megabyte, so the rest goes at once.
  After a memory warning it keeps only the view for two seconds, and longer
  each time that memory is short again soon after.
- [FlatTraffic](Roadwright/Map/FlatTraffic.swift) draws vehicles, parked cars
  and people who wait at a stop over the ground on each frame. Below zoom 2 a
  vehicle is a plain box in its own colour. Parked cars show from zoom 0.65.
  Where a deck passes over, it clears their place to show the deck below.
  Rust's `Parking` says which bay each car stands in. The signal lamps go over
  the vehicles, then the signs, the stops of the bus map and the names of the
  towns. The bus lines lie under the vehicles.
- [TrafficOverlay](Roadwright/Overlays/TrafficOverlay.swift) draws the open
  map layer, one level of roads at a time. It lies over the lane directions
  and under the vehicles, and each deck hides what is below it.
- [MapStudy](Roadwright/MapStudy/MapStudy.swift) reads what the map tells
  beside the open layer: the worst junctions, labels on new roads, the field
  of noise and air, and what is under a finger held still. Rust answers it
  beside the edit queue. [MapBubbles](Roadwright/MapStudy/MapBubbles.swift)
  shows the words over both maps and reads them out in VoiceOver.
- [PlanPainter](Roadwright/Plans/PlanPainter.swift) paints a planned road,
  layout or paste with the painters of the map, so it looks as it will look
  when built. A planned road has a blue edge. Red means it cannot be built.

The native tools live in [Roads](Roadwright/Roads),
[Layouts](Roadwright/Layouts), [Buildings](Roadwright/Buildings) and
[Junctions](Roadwright/Junctions).
The two catalogues share a [sheet](Roadwright/Shared/Catalogue.swift).
Each tool reads the same town and uses the same edit queue and Undo history.

SwiftUI hosts a UIKit map drawn with Core Graphics. [Session](Roadwright/Session.swift)
orders input and background saves. A Swift actor owns the game and sends map
geometry on load and edits, then vehicle positions during play. The UniFFI
bridge links the Rust library in [wasm](../wasm) directly. This shares the
editor, map data, undo and appearance rules. WebAssembly runs only in the
web half of the build check.

## Towns and districts

Open **Menu → Towns & districts** to pause traffic and plan borders.
Choose **New town** and drag to paint, or choose **Box** from the brush size
menu and drag between opposite corners. Switch to **Pan** to move the map.
Pinch to zoom. A second finger cancels the stroke in progress.

Tap **Name & market** to choose a name and a speciality. **Done** returns
to the draft. **Save** applies it. Pick a town and choose **New district**
to paint inside it. The brush protects other towns, neighbouring districts
and any districts inside a town you are editing. Undo takes back one stroke.
After leaving the planner, the usual Undo and Redo buttons work on each
saved edit, including removal.

Tap an area on the map or choose its name at the top. Tap **Report**
to compare populations, markets and industrial jobs. Pick a town in the
report to frame it on the map. A suggested route is an invitation to check
the journey. A vacancy or a quiet market alone cannot tell you a road is
missing. Workers count current job assignments. Visits count actual shop
arrivals over the last game day, recorded while named areas exist. On a
numbered map, arrivals sit beside the jobs, and visits by bus are counted
apart. A blue ring marks a workplace that suits a second town: a shop with
supplies, or one with free jobs. **Show blue ring** in the report goes there.

Borders group existing buildings. To grow a settlement, place homes and
connect them to work and shops.
Gold dots mark shops with an open speciality market. Each district sets its
own speciality. **Edit → Name & market → Remove area** also clears any
districts inside a removed town. Roads, buildings and residents stay put.

These names belong to the map. The save name and play camera stay unchanged.
The [area editor](Roadwright/Areas) uses the web game's borders and markets,
so existing towns and exported copies need no conversion.

## Help

Open **Menu → Help** to read what each tool, gesture and map layer does.
Search it by any word. **Show hints again** brings back the short hints beside
the level. The words come from [the native library](../native/src/help.rs), so
both phones say the same. Change them there when a control changes.

## Settings

Open **Menu → Settings** with the gear at the right of the bar. The screen
keeps your Google account and sound controls together. Sign in, open
**Cloud saves** or sign out here. The folder still opens **Towns**.

Under **Sound & haptics**, choose **Volume & music** to adjust the four
volume levels and music frequency. The levels can be changed while muted.
Use **Try road feedback** to test a road
impact without changing your town. Silent mode mutes game audio. You can
also mute the game, adjust effects, music and ambience, or turn off haptics
independently. These choices stay on this device when you switch towns.

A light tick marks a snap during a drag. A stronger tap confirms a build.
Invalid placements give one warning on release. The town gets quieter when
you pause traffic. Occasional music starts after 30–75 seconds and leaves
three to six minutes of quiet between pieces. The clock speed has no effect
on this timing.

A bell rings for a new letter and a soft chime for a thank-you. Zoom in close
between 07:00 and 21:00 and you may hear a door, footsteps or a mill from the
building nearest the middle. Each plays at most once in three minutes.

[The audio exporter](audio.mjs) uses the web game’s effect catalogue,
instruments, scores and environmental sounds. It renders six fixed arrangements
and three takes of each street sound, and uses the Mac’s `afconvert` to compress the music. Run `scripts/ios.sh`
after changing those sources. The host checks decode the files and render
a road impact and a muted placement into memory.

## Change speed

The clock and budget sit at the top beside the level. The playback
buttons sit in the raised centre of the bottom toolbar.
Tap **Play** or **Pause** to start or stop the town. Tap the speed beside
it to cycle from **2×** to **4×** to **8×** and back to **2×**.
Tapping the speed while paused starts play at the next speed. Leaving the app
pauses the town. Tap Play to resume at the same speed. The app starts at
Normal on a fresh launch. The speed is kept out of town saves.

The clock keeps running while you browse menus, goals, layers, catalogues
and bus lines. Map edits and the district planner hold the clock still.
The level up window holds it too.
Finish or cancel to return to the same speed. If you paused first, the town
stays paused. Undo and Redo leave the clock stopped so you can check the edit.

[Playback](Roadwright/Playback.swift) targets 20, 40 or 80 fixed Rust steps
per second, just like the web game. Each step simulates 0.1 seconds.
Time spent updating or saving the town counts towards the next step.
After a delay the game runs at most three steps in one batch and drops
any longer backlog. A busy town may run slower than the chosen speed.

During play, a [transparent view](Roadwright/TrafficView.swift) draws
vehicles and signal lamps over the map. It requests 60 frames per second
while traffic is active. Another view over it holds the signs and the names of
the towns, which are drawn again only when the camera or the map changes.
Between steps, vehicles follow the same positions, turns and acceleration
curves as on the web. Pausing shows the exact last step, including in the
magnifier.

## Inspect the map

With the play bar showing, tap a road, building or vehicle. The clock
keeps running. Tap the card title for details, tap it again to collapse,
or tap the cross or empty ground to close. Drag or pinch to explore.

With no tool open, hold a finger still on a building, road, junction or bus
stop. A label tells you about it, with the reading of the map layer that is
on. Lift the finger to put it away. It also works with VoiceOver: the map
reads out what is in the middle, and its actions move the map.

- A road shows current traffic, lane delay and how many residents use it.
- A building shows a score out of 100 and what takes the most from it. **Needs**
  lists deliveries, room for shoppers, emissions now and what would help. The
  other tab lists its people, those worst off first, with how they feel and
  how long their drive takes against a quick one. Rows keep their place while
  you look. Tap one to see their trip. Use Back to return to the list. **Move**
  opens the existing building tool and pauses play.
- With **Bus demand** on, the card of a building also says how its people can
  commute by bus and how they commute now.
- The yellow line shows the road or the route ahead. White dashes show
  a resident’s usual way to work. Rings mark home in green, work in blue,
  another destination in gold and the current position in white.
- Tap **Follow** to track a person, delivery or bus. **Stop**, dragging
  or pinching releases the camera. The card stays open. A resident stays
  selected after arriving. A completed delivery leaves the map.

## Resident letters

Tap an envelope on the map or open **Menu → Town overview** and tap the
letter count. Each tap on the count visits the next writer. The card shows
what happened, what would help and the writer’s usual route when available.
A resident with a letter whom you open from a home or a car tells their day
first, and the letter below it.
Use **Pin** to see the problem, **Home** to inspect the household or
**Follow** to find the writer. Dragging still pans the map. Pins disappear
while building.

A letter about a drive counts the good trips that answer it, by the rules of
the town, and names the payment when free build is off. Other letters ask for
quieter roads, a delivery or a way through. When trucks cause the noise, **Show
freight route** folds the letter and fits their route in the free part of the
map. **Show letter** brings the letter back. A resident opened another way
keeps the usual way to work on the map. Tap a heart at home or the thank-you in
**Town overview** to read the reply. Hearts last one game day. Reopening
a town keeps its letters and remaining hearts without paying twice.

## Run buses

Tap **Transport** in the bottom bar. Choose **New line** and tap streets
in order. Hold and slide for the magnifier. Use two fingers to move the
map. Tap an existing stop to share it with another line. The circles
show walking distance. The hint counts the residents and jobs of the first
stop, then the commuters in reach and who gains or loses access. It does not
predict actual ridership. Turn on **Bus demand** in the bar to see under
the route where workers live and work.

Tap **Review** to name the line, pick one of eight colours, see the
residents and jobs of each stop, and set its buses. The bar at the bottom
shows the buses to buy, the daily cost and the money left. Below the
service hours you read the round trip, the wait to expect, how many
commutes pay for the line and the fare. Use the menu beside a stop to insert
or remove stops. Undo on the map takes back one stop edit. **Start line** buys
any extra buses and saves the stops. **Cancel** on the map lets you discard
the draft without spending. A new line starts with two buses, or three when
building is free.

**Lines** opens the list. Each line shows its state, buses, passengers,
queue, and today’s cost and result. Sort by line, name, fleet, on board or
waiting. Choose the same order again to reverse it. The stops below show who
waits there, or that no line uses them.

Choose a line for its details. **Show route** fits the whole route on the
map, and **Show only this line** hides the others, also as you move from line
to line. **Fleet** says what each
bus does. Tap one to find it, or move the last bus to another line once it
is empty. **Copy line** starts a new line with the same stops and schedule.
A line asks before it pauses, before it resumes when that costs money, and
before it is deleted. Deleting a line keeps its stops.

**Bus performance** compares up to seven days in six charts. Tap a bar to
choose its day. In a numbered town, it splits boardings into commutes and shopping. **Stop
pressure** lists the busiest stops, and **Find stop** shows one on the map.
**How we count** explains each number.

Tap a line on the map to open it. Where lines share a road, the one closest
to your finger opens.

Tap a stop for its arrivals, seats, queues and transfers. A line without a
bus on the way gives the reason. A stop can go once no line uses it.

Tap **Schedule** on a line, or use **Service** under **Review**. Choose all
day or three to five periods. Set each period by its buses or by the gap
between them. **At limit** means that more buses would not come more often,
because of the minimum gap. Set zero buses to turn service off for one period.
A line needs a bus in at least one. **Running now** marks the period of the
town clock, and its hours stand out under **Hourly demand**. Tap a bar there
to read its trips and peak load. With three periods or more, **Match demand**
uses each period’s busiest hour, using nearby shifts until there are recorded
trips. **Projected times** lists every trip of the day. The line
reserves its peak fleet. Daily cost follows scheduled hours. **Back**, or a
swipe down, returns to the line and asks before it discards a change.

## Explore the map and town statistics

Tap **Map layers** beside Undo in the bottom bar. Pick **Congestion**
to compare each road’s slowest lane with travel at the speed limit.
**Traffic flow** shows seconds lost per lane. **Lane usage** counts the
vehicles on each lane. The key uses the same colours and ranges as the web map.

Select **Logistics** to trace freight from suppliers to buyers. Busy maps
group nearby sites by goods and show the worst supply in each group.
**Trip access**, **Noise** and **Air pollution** show each plot’s routes or
penalties. **Happiness** colours occupied homes and shows how far parks reach.

On the freight map each link has one of seven states, from working well to
no supplier in reach. The key names and counts them, and a held finger
reads the state of a building in words. Tap a building to see only its own
links.
In a numbered town, Noise and Air pollution also colour the ground with the
estimated penalty at each place. Pick one group in the key to see its plots.

Rings with a number mark the three junctions where drivers lost the most
time. A road you built or changed gets a label that tells how drivers took to
it. In a numbered town the labels hide while you edit.

**Bus demand** starts with **Estimated reach**. It counts workers with no
link, one change or a direct bus between stops within 100 metres of home
and work. **Commuting now** counts only people walking, driving or riding
to or from work. Circles show homes and squares show jobs. Larger markers
represent more workers. Zoom in to separate nearby buildings.

Tap a colour to isolate its group. **Find next** centres a match and folds
the key away. On the bus map it traces one real commute at a time, starting
with the busiest group of nearby homes and jobs. Tap the title to expand
the key, **All** to clear the filter or **×** to turn off the layer. The
key hides while you edit, but stays while you draw a bus line. The layer
stays on when you open another town.

Tap **Statistics** in the layers menu or in Town overview. Compare trip time,
queues, budget, happiness, population and vehicles over 6, 12 or 24 game
hours. Tap a graph or slide the time control to read all six charts together.
A new point appears every 30 game minutes during play. Selecting a reading
holds the chart still while the town runs. Change the time range to see new
readings. Opening a town starts a fresh record. Layers, filters and chart
readings stay out of saves and exports. **Bus performance** opens the charts
of the first bus line, or the list of lines when there are none.

## Check town progress

Tap **Level** at the top of the map to check your goals and see the next
reward. A row with a target shows the place on the map. Open **Other level
goals** for the rest.

On a numbered map, levels 1 to 3 show the next step under the level button.
Its buttons pick the right tool, open the building or its people, follow a
worker or run the clock fast. On an empty map, **Preview a street** sketches
a first street beside farmland, with its length and price. Join the two
circles to build it. Fold the card with the arrow, or turn off **Show map
hints** in the level sheet to keep just the level button. Hamlet and the
scenarios show a short hint beside the star instead. The hints make way while
you build, inspect or use a layer. Sandbox and unlimited towns have no goals.
Free build keeps them.

Open the menu and tap the bar chart for the [town overview](Roadwright/Progression).
The longest queue comes first when there is one, with advice and two ways to
look at it. Then come happiness, the average trip, cars on the road and jobs
filled. A small line shows how the first three changed since you opened the
town. Tap a number to show its layer on the map, and tap it again to hide the
layer. Below are the last day, **Statistics**, **City finances**, your
letters, the road report and the goals. Towns with unlimited buildings have
no missions. They show how fast the town grows instead.

Tap one of the three worst junctions to centre the map there. The number of
cars held up is the time drivers lose each minute divided by 60. **Review
traffic** in the goals opens the longest queue with advice. Without a queue
it shows Congestion at the worst junction.
After a road edit the comparison appears once people travel to the same job
again. Once at least three commuters repeat the trip, a banner compares
their average commute times before and after the edit. Other changes in town
can affect those times too. Tap the banner for live results or close it
with the cross. Opening a save starts a fresh comparison.

On a numbered map, **Road report** says who was faster or slower after the
last edit, and how many loads arrived. Tap a queue to open the lanes where
it stood.

At midnight a short report appears above the controls. It shows who got to
work on time and the operating result, with deliveries and buses. On a
numbered map it also names the shift income that late workers missed. The
last line opens the road report or finds the worst junction. Tap the report
to dismiss it. The report waits for level rewards and stays for 15 seconds
of play. Reopening a town keeps its last result in the overview without
showing the report again.

Open [City finances](Roadwright/Accounts) in Town overview for today's income,
expenses and cash change. Tap **Cash change** to see each payment. Select
a day in **History** to inspect up to seven saved statements. **Operating**
shows recurring income less service and upkeep. **Cash change** also counts
rewards, purchases, road edits, refunds and repair relief. On a numbered map
each day is compared with the one before.

Open **Daily forecast** to check current taxes, upkeep and scheduled buses,
and what changes the balance. The forecast skips the opening day and days
that ended in free build when estimating variable income. Free build hides
**City finances**.

When you level up, a window shows the reward and holds the clock. Tap a new
building to place it. From the window you can also expand the map, plan a
second town or see the next goals. At level 2 you can pick a new road there.

### Free build

Open **Menu → Settings** and switch on **Free build** to make roads and buses
free. The balance on the map then says "Free build". Days pay nothing while
it is on. The town keeps its cash, missions, building deck and tile rules.
Turn it off to resume spending. Each town remembers the switch, including
when you export it to the web. New towns start with it off. The sandbox is
always free, so it has no switch.

## Expand the town

Open **Town overview → Map tiles**. The map shows the terrain and roads.
In Hamlet and the scenarios a plus marks each neighbouring tile while you
have a token. Tap one to select it, then **Unlock** to spend one token.
You can change your selection or close the sheet without spending anything.
Unlocking is permanent and leaves road Undo and Redo alone.

On a numbered map a tap on a plus scouts the tile first, with or without a
token. Its card shows the terrain and the sites found there. Tap a site to
see it on the map. White lines there show the street it still needs. The
card at the bottom, or beside the site on a phone on its side, leads back to
the tile. The card of a tile warns when the
purchase would leave no token for a site the town needs. It can also swap an
empty outer tile for this one. **Undo the exchange**, or Undo on the map,
takes a swap back.

When the tokens of the town cannot reach a site it needs, the card offers
the tile on credit and says how many tokens the town owes. The next awards
repay them before they give a token. A purchase closes the card, unless the
town now lacks a site: then the card that offers the way out opens. A swap or
a tile on credit leads to its site on the map. From level 2, a town with
people is told there is room for a second town.

Level rewards give you tile tokens. Towns with missions turned off cannot
earn new ones. **Try all in a copy** opens every tile in a separate town.

## Draw a road

Tap **Roads**. Choose Streets, One-way or Highways. Each card shows the
lane directions, speed and number of lanes. Drag the sheet up for more
choices. A lock shows the city level that opens that road. Highways also
offers **Slip road** and **Interchanges**.

Every price for a road edit is followed by the change in daily upkeep, when
there is one.

**Try all in a copy** creates a separate town with all roads, buildings
and tiles unlocked. It keeps your budget. The original stays in Towns.

Pick **Street**. The clock stops. Tap the left street to pin the
start. For a closer look, hold and slide before lifting your finger.
The yellow dot shows where the next segment starts.
The magnifier stays at 1.8×. It moves away from the road and bend guide
and can shrink near an edge. While you drag, the app reuses the map
behind the preview and draws the magnified area at its own scale.

- On a town road, drag from the start to the end in one stroke. Trace
  a bow for a curve. Hold still until the lens appears before sliding
  if you only want to place the start. A rejected end keeps the start.
- Tap ahead to continue smoothly from the +. Tap at a right angle for a square corner.
  Choose **New street** to start elsewhere without joining the two streets.
- For a curved bridge, touch above the middle of the river, drag to the
  right street and lift. The dashed lines show how the bend is set.
- Drag from the yellow dot at a dead end for a smooth continuation.
  In open ground you can also trace a bend with your finger.
- Two fingers move and zoom the map. A second finger cancels the current
  drag and keeps the start. Tap the pin to clear it.
- While you drag, the road shows as it will look when built. A valid
  segment is built on release. Check its price while dragging.
  Red means the street cannot be built. **Undo** refunds the last segment
  and puts the dot back at its start while building.
- Tap the road name to switch types. A one-way road follows the direction
  you draw. On expressways and motorways, choose **One side** or **Both
  ways** before tapping the card. Country roads always run both ways.
- With **Both ways**, draw along the median. Both sides build and undo
  together. When extending a pair, the curve follows the existing heading.
  Switching between a median and a single road clears the pin.
- **Done** returns to the play controls. Undo stays in the same position.
  Undo and Redo history last until you reopen the town.

### Road options

At city level 5, tap **Ground**, **L1** (blue) or **L2** (violet) on the
right of the map while drawing. Set the start, then tap another height to
draw a ramp. Allow at least 40 m per level. Undo returns to the previous
pin and keeps the selected destination height. A pin on a road end takes
its height. A white circle marks a junction. A bridge symbol means the
roads pass without joining.

For other settings, tap the sliders beside **Done**. Close the sheet to
keep drawing from the same pin. Undo and Redo also work inside the sheet.

- **Smooth turns on tap** follows the direction of a road at a dead end.
  Turn it off for straight taps. A short turn or held radius takes priority.
- With snapping on, look for **Parallel** and the distance between the
  centre lines when drawing alongside a straight street. **Junction**
  means roads meet. An **Overpass** crosses without joining.
- **Snapping** aligns points with nearby roads and guides. Switch it off
  to aim more precisely. You can still connect by touching a road.
- Drag from a road end for a **Wide curve**. Choose **Short turn** for
  a tight corner followed by a straight stretch on the ground. With
  snapping on, **Hold radius** follows a circle from a road end. Adjust
  the radius with minus and plus. Drag from a separate corner to set the
  bend by hand.
- On a single one-way road, choose **Reverse traffic** before building
  the first piece. The arrows point back towards the pin. **Add slip
  lane** gives traffic room to slow down or speed up beside a slip road.
  Switch it off to use the kerb lane directly.
- Back drops the pin and clears the direction. Done on the map resets
  the options. Town files contain only built roads.

## Remove a road

Choose **Roads → Bulldoze**. Tap a road or slide along it with the
magnifier. The red highlight shows exactly which piece would go, with
its length and refund above the toolbar. On divided roads, select one
side at a time. Lift to select, then tap **Remove** to confirm. Back
clears the selection. Tap **Bulldoze** to return to the road catalogue.

**Undo** restores the road. **Redo** appears next to Undo in the tools
and above it on the paused play bar. Drawing a new road or making another
edit clears Redo. Restoring a road does not bring back vehicles cleared
from it.

## Build a parallel road

Choose **Parallel** on a road tab. Pick 40, 60, 80 or 120 m between
road centres and tap a road card. Tap beside a ground road on the side
you want. Slide across the road to change sides. The preview follows
bends and shows where the new road meets other streets. A new one-way
road follows the nearest lane of a two-way road. Beside another one-way
road, it runs in the opposite direction. Check the arrows before building.

Lift to check the price. Tap **Build** to place the whole road or Back
to cancel. One Undo removes it and refunds the price.

## Add a highway exit or entrance

Inspect a motorway or expressway, or open **Roads → Tools**. Choose **Add exit** or **Add entrance**. From Tools, tap a
highlighted highway edge. The arrows show which
way cars travel. The first curve is a suggestion. Tap a town road ahead
of the exit or behind the entrance to connect it. An open end still needs
a road. **Back** lets you move the highway attachment.

Check the extra lane and the price before tapping **Build**. The guided tool
needs space for a lane and a ramp of at least 30 m. To draw a short ramp
or a direct merge by hand, use **One-way → Slip road**.

## Build a roundabout, interchange or turn lanes

Open **Roads** and tap **Junctions**. Pick a card, then tap
the map to preview. The clock stops. Red means the layout cannot be built.
The message explains why. Tap another spot to move the preview.

- **Roundabouts**. Choose Small or Roundabout at level 1, or Two-lane at
  level 2. Slide over a road, a junction or open ground. Dots show where
  roads will join the ring. Incoming traffic yields.
- **Interchanges**. Preview a locked card on the map. At level 5, choose Diamond, Cloverleaf, Partial
  cloverleaf, Trumpet or Diverging diamond. On open ground, press at the centre and drag
  to turn in steps of 1°. Tap the rotation button to adjust the preview by
  1°, 5°, 15° or 90° in either direction. A straight
  highway sets the angle itself. Tap away from it to use your last manual
  angle again, even if the previous spot was blocked. Pan or zoom with two
  fingers. Back or a new layout resets the angle.
  Leave at least 240 m of straight highway on each side.
- **Turn lanes**. Choose Crossroads to build across a road, or T-junction
  to add an arm on the side you touch. Tap an existing junction with either
  card to keep its shape. Yellow stripes show the new left-turn lanes.

Lift to check the price. **Build** places the whole layout and saves it.
**Undo** removes it in one step and refunds the price. Back clears a
preview. Tap the layout name to switch choices, or close to return to play.

## Change an existing road

Tap a road during play to see its type, lanes in each direction, speed limit
and traffic. Open **Properties** for width and bus lane details. **Add lane**
and **Reshape** start at the tap. **Upgrade** previews the chosen road.
Tap **Apply** to confirm. **Remove** highlights the segment before removal.
Use Back to drop the selection and Close to return to play.

To work on more roads, open **Roads** or tap the road name in the toolbar.

- Choose **Upgrade**, then a road card. Tap a road or drag along several
  to change them together. Drag in the direction you want one-way traffic
  to run. Tap a matching one-way road to reverse it. Upgrade one side of
  a divided highway at a time.
- Choose **Reshape** to return straight to the map. Drag a ground road
  to bend it or a junction to move all its arms. For a precise move,
  tap to pin it, zoom in, then tap the destination. Back drops the pin.
- Hold to check the preview, arrows and price. Lift to apply.
  Red explains why a change would fail. A wider road can move a building
  back, but cannot tear one down. Bends must keep driveways connected.
  A second finger cancels the gesture. Undo reverses the whole edit.
- Choose **Draw** and a road card to start building again.

## Lay out blocks

Choose **Grid** on a road tab, pick 64, 92 or 128 m blocks and tap a
road card. Tap the first corner and the end of one side. The guide turns
in 15° steps and marks each cross street. Hold on the far side to check
the price and layout, then lift to build. One-way grids keep two-way
streets around the edge. Back removes one pin. Undo takes out the whole grid.

## Lanes and traffic

Open **Roads → Tools**. Traffic pauses while you work.

- **Paint bus lane** reserves a kerb lane on a street with at least two
  lanes that way. Tap one side or trace several segments. Start on a
  reserved lane to reopen it. Hold to see the price or refund.
- **Add lane** and **Add bus lane** widen a stretch. Drag along a kerb
  or tap the start and end separately. The yellow marker points outward.
  Check the stripe and price before tapping **Build**. Green outlines show
  where buildings move, purple marks noise and red blocks demolition.
- **Remove lane** previews the outer lane on one road segment. Tap a
  highway or a street edge, or choose **Remove lane** in the inspector.
  Removing a ramp also removes its unshared auxiliary lane. Undo restores
  both. For leftover lanes in old towns, select the widened stretch and tap
  **Remove** to confirm. Keep one lane each way. Reopen bus lanes first.
  Roads with custom junction rules are protected. Undo restores the lane.
- **Clear traffic** selects vehicles within 18 m of a tap or stroke.
  Check the rings and count, then tap **Clear** or go back to cancel.
  Clearing trips cannot be undone. Roads, buildings and their edit
  history stay in place.

## Edit a junction

Tap the crossroads next to the house. The clock stops until you pick a
junction. Then the town runs on behind the panel, if it did before. If the
panel covers the junction, the map moves to show it above or beside the
panel. Tap a yellow ring or slide to it with the magnifier. On a new River
crossing map, build the bridge first to get a junction at each end.

- **Layouts**. Preview **Add turn lanes** or choose a roundabout size at
  the selected junction. Select a ring entrance for **Roundabout slips**.
  Check the preview and tap **Build**. The traffic summary shows flow,
  mean delay, queues and approaching turns.
- **Signs**. Pick the direction traffic comes from in the diagram or the
  row below. Choose None, Yield or Stop. Priority applies along the whole
  road. Local signs override it. Working lights suspend the signs.
- **Lights**. Turn lights on for automatic phases. Pick a phase and use
  minus or plus to change its duration. Tap an incoming lane to change
  its light. Dashed green turns give way. A green can include U-turns
  even when one approach has no left exit. U-turns give way. Scroll for phase order, adding
  or deleting phases and restoring automatic phases. The card at the top
  tells which phase has the lights and how many seconds are left, with the
  clock beside it. Below the lanes you read how much of the green was used,
  its share of the cycle, the longest queue and how long the sample is. After
  a change to the times it also shows the numbers from before.
- **Lanes**. Choose an incoming lane and tap a destination to change
  where drivers may go. Ways out that the lane does not have are dashed in
  the diagram, and you can tap them there too. Lanes are numbered from the kerb. Each road
  must keep a way out.

Edits save immediately. **Undo** also works inside the sheet. **Reset
junction** restores automatic connections and removes local signs and
lights, but puts back the lights a crossover has by default. It leaves
priority roads alone. **Done** returns to the map to
choose another junction.

## Place, move and remove buildings

Tap the **house** next to Roads. Pick Homes, Shops, Offices or Production
and tap a card to return to the map. Pull up to see the full catalogue.
Tap the name in the toolbar to return to the last category. Swipe down to
keep the current tool. Undo is also available inside the catalogue.

In a deck, each card shows how many you have left. Buildings with none
left stay in place but cannot be selected. River crossing starts with no
cards. **Copy with unlimited buildings** creates a separate
local save and selects a small home. The original stays in Towns. The copy
keeps the road budget, terrain rules and current town layout.

Hold near a street and slide to see where the entrance meets the road.
The labels tell the estimated satisfaction, noise and air of the place, and
the homes in reach of a shop or park. The ground shows how the noise and air
would be with the building there, and circles show how far it could reach.
Red means the site is blocked. Lift to place one building. Tap another site
to place another of the same kind.
To put up a row, slide along a road at once, without holding first. A building
goes up at each free spot on that side. A second finger ends the row. One Undo
takes the whole row away.
Tap the model name in the bar to switch tools.

- **Move building** highlights the building you tap. Tap a new site or
  drag and lift to move it. Back cancels the selection.
- Tap a building and choose **Demolish** beside **Move** to select it
  directly. **Bulldoze** also selects buildings and roads. Check the red
  outline and the warning, then tap **Remove** or **Cancel**.
  Bulldoze stays active so you can select the next target.
- **Remove building** highlights the plot in red. Check the selection
  before pressing **Remove**. Removing a home causes its residents to
  leave town. Undo can restore the structure.
- **Undo** reverses the most recent building, road or junction edit.

## Google sign-in and cloud saves

Choose **Sign in with Google** in Settings or Towns. Use the same Google
account on the phone and the web. Switch between **On device** and
**Cloud saves** at the top of Towns.

Tap **Download & Play** to open the latest save, or expand **Earlier versions**
to choose an older one. The town starts at normal speed and stays available
offline under **On device**. Each download creates a separate local copy.
Choose **Upload** on the copy to start its own backup history. Leaving the
cloud list during a download keeps your current town open.

New games save locally and back up automatically while signed in. Choose
**Upload** for an existing town or **Upload file** for a JSON export.
The example and tool-testing copies start local. The refresh button at the
top of Towns syncs pending edits and checks for new cloud saves.
During play the app groups changes for up to a minute.
It retries on launch, on returning to the app and when connectivity returns.
The latest three revisions per save format stay in each history. **Stop
backup** and **Sign out** leave cloud history intact. Local towns remain
visible to anyone using the phone.

[Cloud](Roadwright/Cloud) uses the web project's public Supabase configuration
and the [same private bucket and RPC](../supabase/migrations/20261213000100_town_backups.sql).
In Supabase Auth allow `com.playroadwright.dev://auth/callback` for development
and `com.playroadwright.ios://auth/callback` for TestFlight. The callback scheme
comes from the bundle identifier. Allow the exact redirect for any custom ID.
Google still returns to Supabase first. The system sign-in sheet handles the
app callback and the one-use PKCE verifier lives only for that attempt. If
the app quits during sign-in, start it again. The session goes in Keychain.
The button artwork comes from [Google’s iOS assets](https://developers.google.com/identity/branding-guidelines).

The [cloud checks](CloudCheck.swift) use a [test server](CloudServerCheck.swift)
to exercise refresh, interruption, retries, sign-out, account isolation and
restore. To check a real account, upload a town on the web, restore it on
iOS, rename and upload the copy, then restore that copy on the web.

## Saves and recovery

Open the menu and tap the folder for [Towns](Roadwright/Towns). Choose
**New game** to roll a random map, enter a seed from 0 to 4294967295, or
play the original **Hamlet**. The three web scenarios are here too.
Choose **River crossing**, **Freight district** or **Morning peak** to
start with a challenge.

A numbered map plays by the same rules as in the web game, also after an
import, a cloud download or **Save a copy**.

Type a name or keep the suggested one. **Start game** and **Import** each
create a separate local save. Older saves and copies stay in the same list.
Tap a town to resume it, the pencil to rename the current town or the share
button to export a JSON file for the web game. The save button beside
**Resume** saves immediately and shows a checkmark once saved.

Each row has a picture of the town, its people and the size of its file. A file
that does not open says **Unreadable save**. A picture is drawn when its row
first appears after a save, one town at a time. It stays in the Caches
folder of the device, is never part of a save or a backup, and goes when the
town does. Add one to `SavedPicture.art` in
[SavedTown.swift](Roadwright/Towns/SavedTown.swift) when the look of the map
changes, so every picture is drawn again.

**Save a copy** takes a snapshot under a new name. Autosave stays with
the original. While signed in, the copy has its own cloud history. If
offline, it waits on the device until that account can sync.

Use the trash button beside an inactive town and confirm **Delete local
save** to remove it from this device. Export first to keep changes that
haven’t synced. Cloud versions stay available in **Cloud saves**. Download
one to recover a local copy. To remove the current town, open another first.

**Start sandbox** saves your town and opens the original layout of its
map or scenario with all tools and tiles, unlimited buildings and Free
build. There are no missions or daily earnings. If saving fails, the town
stays open. The clock shows **Sandbox** during play. Use **Menu → Exit →
Exit sandbox** and confirm to discard the sandbox and return to your town.
The sandbox lives only in memory. Quitting the app discards it. It never
appears in local saves or cloud backups. Use **Try all in a copy** instead
to keep playing a separate copy of the current layout with its budget.

Files are replaced atomically after edits, every 100 ticks during play and
when the app becomes inactive. The most recently opened town resumes on
launch. A failed import keeps the active town. If a local file cannot open,
use its share button to recover the original bytes. Keep an exported copy
before removing the app.

The [round-trip check](roundtrip.mjs) and [Swift host tests](Check.swift)
run in `scripts/ios.sh`. They compare a straight bridge with the web
editor, reload from disk and check another 50 simulation ticks.
The [town checks](TownsCheck.swift) compare native starts with web saves,
switch slots, rename a town and recover a damaged file.
The [numbered town checks](NumberedTownCheck.swift) take every way into a
town and see which rules it plays by. The [goal checks](GoalsCheck.swift)
follow the guide from an empty map to a worker and read a day with a queue.
The [land checks](LandCheck.swift) buy, borrow and swap tiles and tap each
button twice. The [building card checks](BuildingCardCheck.swift) read the
people and the freight route of a made-up town that has grown for days.
The [sandbox checks](SandboxCheck.swift) cover failed saves, returning
to the original, deleting local copies, offline backup and cloud recovery
with a test server. The web game also reads a named copy with Free build on.
The [playback checks](PlaybackCheck.swift) cover late updates, pausing
and resuming, and saving in the middle of a batch with moving traffic.
The [speed checks](PlaybackSpeedCheck.swift) cover all three rates,
switching mid-step, saving at Fastest and resuming after editing.
The [map reading checks](MapStudyCheck.swift) cover the held finger beside
taps and pans, and where its label goes. The [row checks](BuildingRowCheck.swift)
put up a row and take it back with one Undo. The [plan checks](PlanCheck.swift)
cover the heights, paint and refusals of a road preview.
The host tests also cover rapid taps, bends, undo, cancellation, damaged files,
future versions, separate slots, zoom and magnifier bounds. Test the
Files picker, real touches, offline relaunch and frame times on a
physical phone separately.

## Benchmark a large town on a Mac

Run `scripts/ios.sh benchmark` from the repository root. It builds optimized
Swift and Rust host code, imports the web game's [Alderhaven save](../app/src/towns/playtests/level-100.json)
into a temporary folder and removes the folder afterwards. It needs no device
or player saves. Compare runs on the same Mac with other builds stopped.
The command prints percentiles in milliseconds and writes the samples to
`target/ios-benchmark/results.json`. Copy the file before running again.

Set `ROADWRIGHT_PREVIEWS=1` to time one step of the road, layout and paste
previews instead: the plan in Rust, and its drawing on the map and in the
magnifier.

Each speed runs at 09:00 and 22:00. The evening starts from a copy of the
original advanced by 1,300 ticks. Each run lasts 200 ticks with two
autosaves. Each final save must reload and match a separate replay.

- **Simulation.** Normal allows 50 ms per tick, Fast allows 25 ms and
  Fastest allows 12.5 ms. Live timings include
  the worker and delivery to the main actor. Catch-up batches and batches
  with saves are reported separately. The replay measures elapsed time and
  thread CPU time for individual Rust calls through Swift without drawing.
- **Drawing.** The app's vehicle drawing code runs in a 390 × 844 point
  bitmap at 3× scale. The benchmark forces 60 redraws while paused, then
  requests a draw every 16.67 ms during play. It counts skipped requests
  and reports gaps over two frame periods. This measures the vehicle layer
  on the Mac. It omits the map background, lamps, UIKit and screen display.
- **Input.** A cancelled touch goes through the normal input queue. The
  first timing measures the delay before the main actor can submit it.
  The second includes that delay and the wait for the worker to finish.
- **Memory.** Peak resident memory is the high-water mark of the whole
  benchmark process so far. Load is the Mac's one-minute load average
  after opening the town.
