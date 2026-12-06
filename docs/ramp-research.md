# Slip roads and building roads precisely: research and recommendation

Written 2026-12-05.

## 1. What was missing

- A split only happened at the end of a one-way road. `fork` in
  `sim/src/editor.rs` needed every road at the node to be one-way, so one
  lane could not leave a two-way road such as an Avenue.
- A road drawn onto the middle of another made a plain junction: the road
  was cut, the new road met it square on, and the priority rules applied.
  No lane peeled off.
- No road could gain a lane before an exit. The upgrade tool changes whole
  roads, and no road had more lanes one way than the other.
- The sim already lined lanes up across roads that run on into each other
  (`lanes.rs`), and drivers already merged out of a lane that ends
  (`world.rs`). Most of the missing work was in the editor and the drawing.

## 2. How other games do it

| Game | What it does | Lesson |
|---|---|---|
| Cities: Skylines 2 | The official way to make a ramp is to build a short piece of highway with one lane more and join a one-lane highway to that lane. Players say drivers cross lanes late at exits, and miss drawing lane rules by hand. | The extra lane is the right model, but the player should not have to build it by hand. |
| Cities: Skylines 1 with mods | The TM:PE lane connector draws lane links. Node Controller gives a "stretch" or "nodeless" join, so a change of width is not a junction. | A change of width should not look or act like a junction. |
| NIMBY Rails | A branch is made by moving the pointer over a track: it snaps to it and shows a branch icon. A parallel track is fixed to a point along another track, plus an offset. | Branching off is a gesture on the side of what is there. |
| Precision Engineering (CS1 mod) | Shows length, angle and slope. Ctrl snaps to 5° steps; Shift shows more. | Numbers and modifier keys for accuracy. |
| Road design manuals | An exit either adds a full lane after a short taper and leaves from it, or peels off the kerb lane with no added lane. The added lane's length depends on speed. | Size the added lane from the speed limit. |

Sources:
[CS2 road tools](https://paradoxinteractive.com/games/cities-skylines-ii/features/road-tools),
[CS2 ramp complaints](https://steamcommunity.com/app/949230/discussions/0/4030223677062468737),
[Traffic mod for CS2](https://github.com/krzychu124/Traffic),
[TM:PE nodes, segments, lanes](https://github.com/CitiesSkylinesMods/TMPE/wiki/Nodes,-Segments,-Lanes),
[Node Controller wiki](https://github.com/kianzarrin/NodeController/wiki),
[NIMBY Rails track wiki](https://wiki.nimbyrails.com/Track),
[Precision Engineering](https://www.github.com/Simie/PrecisionEngineering),
[TxDOT ramp terminals](https://www.txdot.gov/manuals/des/rdw/chapter-15-grade-separations-and-interchanges-/15-7-ramps---direct-connectors-/15-7-7-ramp-terminal-design.html),
[TxDOT speed-change lanes](https://www.txdot.gov/manuals/des/rdw/chapter-9--mobility-corridor-facilities--5r-/9-4-ramps-and-direct-connectors/9-4-4-acceleration-and-deceleration-lengths.html),
[NCHRP on speed-change lanes](https://www.nap.edu/read/22743/chapter/4).

## 3. Recommendation, in order

1. **Slip roads from the side of any road.** Draw a one-way road off the
   side of a road, out to the right of its traffic and within 60° of it. It
   leaves along the road, and the road gains a lane by the kerb before it,
   long enough to slow down in from the road's speed. Drawn onto a road
   from the right, it joins by a lane to speed up in, which then ends.
   *Built.* The player can turn the lane off (key L): the slip road then
   leaves straight from the kerb lane, or joins straight into it. *Built.*
2. **Roads with more lanes one way are wider on that side.** *Built.*
3. **Upgrade part of a road.** A drag over part of a road splits it at the
   ends of the drag, and a "+1 lane on this side" choice makes turn bays
   and lane drops by hand.
4. **Snap to lanes.** Guide lines from kerbs and lane edges, as well as the
   middle of the road.
5. **Accuracy in general**, by value for the cost:
   - Drag a junction or a bend after it is built.
   - Shift to turn snapping off for a moment; Ctrl for 5° steps.
   - Type a length while drawing to lock it.
   - Later: ready-made junctions, such as a crossing with slip roads or a
     diamond interchange.

## 4. What changed in the sim to make slip roads work

- Roads that leave a node side by side, as in a fork or at a slip road,
  are cut back to where their kerbs part. Before, the junction took most of
  each road. A road whose lanes go straight on past a slip road is not cut
  back at all.
- Lanes that run on are lined up where they lie across the road. A lane
  added by the kerb starts empty, and the lanes beside it go straight on.
  This also changes a road that widens from one lane each way to two: the
  lane goes on next to the middle, not by the kerb.
- A lane added beside a slip road lies outside the kerb the road had, on a
  one-way road too, so the lanes that were there stay where they were. The
  lanes of a plain one-way road still lie either side of its middle.
- Where a road runs on into another, the junction takes room for as far as
  the kerb of the lanes between them moves across: none where the lane by
  the kerb leaves for a slip road and the others go straight on.
- A road out that runs back beside the road in is no way to go, so the
  traffic the other way cannot turn into a slip road.
- No stop line is painted where a road only gains or loses a lane.
- The upgrade tool takes a road for the kind it is without the lanes added
  beside its slip roads. A road changed to another kind keeps those lanes,
  unless it is turned round.
- A slip road with no lane beside it only cuts the road where it meets
  it, and both pieces keep their lanes. Each lane of the road goes
  straight on. The kerb lane also leads onto a slip road off, and a slip
  road on leads into the kerb lane. The player gets one by turning the
  lane off, and where the lane has no room: where the road has all the
  lanes it can, or too near a junction on both sides of it. A slip road
  is never refused for want of its lane.
- Where two ways come into the same lane within 60 degrees of it, the
  angle of a slip road, as where a slip road joins straight into a lane,
  the one that joins from a one-way road at the side gives way to the one
  on the road that carries on, whatever the speed limits
  (`junction::gives_way`). So a straight slip road, which joins at an
  angle, gives way too. A side road that turns into a road at a
  T-junction comes in at more, and a two-way road that bends into another
  is no slip road: the rule leaves both alone.

### The flip: a one-way road drawn from its end

- A one-way road runs the way it is drawn, so a slip road on had to be
  started out in the open and ended on the road it joins. With the flip
  (the F key, or the Flip button beside Snap) the road is drawn from its
  end: its traffic runs from the pointer to the first click. A slip road on
  is then pulled out of the road it joins, the same as a slip road off.
- The arrows along the road being drawn show the way its traffic will run.
- The flip can change until the first piece of the road is built. A road
  drawn on in pieces keeps it, so the pieces are one road that runs
  towards the first click. It goes off when the road is finished or
  stopped.
- A plan is always the road as its traffic runs (`Options::flipped` in
  `sim/src/editor.rs`): only the road tool knows which end the pointer is
  at.

### How a fork looks

- A node is a fork where three or more roads meet, every way through runs
  on ahead, and no two ways cross: where a slip road leaves or joins a
  road, and where a one-way road splits or two join (`junction::is_fork`).
  Two ways cross when they come in by different lanes, leave by different
  lanes, and their paths cross. A one-way street that joins another at a
  right angle is no fork, though no ways cross there: its traffic turns.
- At a fork the surface is what the lanes sweep (`wasm/src/forks.rs`). The
  road that carries on is drawn through it. Each lane that leaves it or
  joins it is a sweep: its road, as wide as it is, carried back along the
  turn of the lane to the fork. Near the fork a part of the sweep lies
  under the road it leaves, so the kerb of a slip road comes out from
  under the kerb of the road once, at the nose, and each of its kerbs is
  one smooth line from the lane to the road.
- A sweep never reaches past the kerb of the road at the fork. Where the
  road that leaves is wider there, as where a road splits into wider
  ones, the edge of the sweep eases out in a smooth S along the whole
  turn, so that the road is as wide as it is where the sweep ends.
- A sweep has the colour of the slower of the two roads that its lanes
  join, so it lies under the faster one.
- No stop line is painted at a fork: traffic there merges. But where the
  player put up lights at a fork, or a sign on a road into it, drivers
  wait, and the line is painted across that road. The fork is laid as a
  fork all the same.
- A lane that no lane leads into starts empty, and a lane that leads into
  no lane ends (`lanes::starts_empty`, `lanes::ends`). Where the road
  carries on there, the kerb eases across in a smooth S over 1 in 6
  (`wasm/src/tapers.rs`). It does so before the lane starts and after it
  ends: beside the road that has no such lane, along the curve of that
  road, and through the room of the junction between the two. It takes at
  most a third of that road. The piece that has the lane is laid kerb to
  kerb from end to end, so a car in a lane is on the road wherever it is:
  the ease draws, it does not drive. A two-way road that widens eases the
  same way on both sides. A lane that lies inside the kerbs of the road
  before does not ease: a one-way road with one lane is as wide as two, so
  it runs on into two lanes at the same width. Over water the strip that
  eases a lane across has a deck of its own under it (`Sim::bridges`).
- The junction still takes 7 m from each road where a lane starts or ends
  (`TAPER` in `graph.rs`): lanes and cars depend on it.
- A solid line is painted between two lanes that part or come together at
  a fork, along the edge of the lane that leaves or joins, from the fork
  to the nose: where the surfaces that the two sweep part
  (`forks::paint`). It is a kind of marking of its own, drawn as thin as
  the lines between lanes and a little stronger. There is none where one
  of the two lanes goes both ways, as beside a slip road with no lane of
  its own: the line would lie across the kerb lane.
- The lines between lanes that run on side by side, and the line down the
  middle of a road, go on through a fork and through a node where a road
  gains or loses a lane, where there is more than 4 m to paint. They stop
  at a junction where traffic waits, as before. No line is painted
  between two lanes where a way leads across it, as where the player
  joined each of two lanes to the lane across and the one beside it.

## 5. Round loops

A loop of a cloverleaf turns through three quarters of a circle. The road
tool stopped an arc at a half circle, so a loop took three clicks, each
with a radius of its own, and came out lumpy.

### How other games do it

| Game | What it does | Lesson |
|---|---|---|
| Cities: Skylines 1 and 2 | Simple Curve is three clicks: start, bend, end. Complex Curve is four. Continuous chains them. Players make a circle from quarter circles laid on guide lines. The Advanced Road Tools mod has a circle with a radius set in steps by keys. | Players want to see a radius and repeat it. |
| Transport Fever 2 | The bend comes from the angle of the drag, and it snaps to straight within about a degree. Mods add an exact radius. | The pointer alone can set a bend, with a snap for the exact case. |
| SimCity (2013) | Separate arc and circle tools. | Round roads are worth a tool of their own. |
| Red Blob Games, "Curved paths" | Roads as lines and circular arcs. | A circular arc is the simple, exact shape for a bend. |

Sources:
[CS2 roads guide](https://gameplay.tips/guides/cities-skylines-ii-roads-guide.html),
[CS2 road tools](https://paradoxinteractive.com/games/cities-skylines-ii/features/road-tools),
[A cloverleaf with Advanced Road Tools](https://en.number13.de/cities-skylines-perfect-cloverleaf-interchange-with-advanced-road-tools),
[Transport Fever 2 curves](https://steamcommunity.com/app/1066780/discussions/0/1740012252801213384),
[SimCity road construction](https://primagames.com/eguides/simcity-eguide/essentials/roads/road-construction),
[Red Blob Games, Curved paths](https://www.redblobgames.com/articles/curved-paths/).

### What this step does

- A road that carries on from another is an arc through the pointer, as
  before, and the arc now goes on past a half circle, up to 300° of turn
  (`MOST_TURN` in `sim/src/editor.rs`). Further round, or tighter than a
  road can bend, the road is straight, and Shift gives a straight road, as
  before.
- A piece of road is one curve, and one curve is only round up to about a
  third of a circle: at a half circle of 30 m it is half a metre off, and
  its lanes with it. So an arc that turns more than 120° (`PIECE_TURN`) is
  built as equal pieces of one circle, with a plain node between each two:
  150° is two pieces of 75°, and 270° is three of 90°. An arc of 120° or
  less is one piece, as before.
- All the pieces are one click: one plan, one payment and one step of
  undo. The preview is the whole arc as one line, with its whole length.
  A plan holds its shape as one curve or as an arc of a circle
  (`editor::Shape`, `curve::Arc`), and only building cuts an arc into
  pieces.
- Where the arc crosses a road it makes a junction, as any road does. Each
  stretch between two junctions is then laid as equal pieces, so no piece
  is ever a short stub beside a junction.
- Between two levels, the piece that ends at the pointer takes the whole
  climb, and the pieces before it stay at the level of the start. The
  rules for ramps apply to that piece.
- A round join. With Snap on, a one-way road whose end is brought to the
  side of a road snaps to the place close by where an arc from its start
  runs into that road along its traffic, to within a degree. So a loop is
  two clicks: start on the side of one road, and bring the pointer round
  to the side of the road that crosses it. The start may be a click on the
  side of a road with the pointer already behind it: the loop then leaves
  along the traffic there. Where no arc fits, the road is as before. A
  road from the side of one road straight across to the side of another
  beside it stays straight too: a half circle there would be a turn back,
  which is the less usual road (`TURN_BACK`). A first piece off the road
  gives the heading for one.

### Bend: a road drawn by its corner

A road started on open ground, or from the side of a road, started
straight: the player could not say first which way it leaves and where it
turns. The Simple Curve of Cities: Skylines does that with three clicks:
start, bend, end. So the road tool has a mode for it, Bend, beside Curve
(key C).

- Three clicks make the first piece: where it starts, its corner, and where
  it ends. The road leaves the start towards the corner and arrives at the
  end coming from it (`Bezier::around`). It never reaches the corner: the
  corner is only a place to aim at, so it has no level and joins nothing.
- After the first click, a thin dashed line runs from the start to the
  pointer, with its length in the note. After the second, both legs show
  as thin dashed lines, with a small mark on the corner, and the road
  between them shows as any road being drawn does.
- The road then carries on from where it ended, and each further piece is
  two clicks: corner, end. A piece that carries on has its corner on the
  line straight ahead, level with the pointer, so two pieces never meet at
  a kink. So has a piece from the end of a road that was there, or from
  the end of a one-way road that it splits from.
- A one-way road started on the side of a road, with the pointer within
  the slip angle of the traffic there, has its corner on the line of the
  traffic too. It then leaves along the road, as a slip road drawn in
  Curve does. With a corner left free there, the slip road could leave
  the road at a slant of up to 60°.
- With Snap on, the first leg from open ground or from a junction turns
  to round angles and sticks to the guide lines, as a straight road does.
  The second leg turns to a round angle from the first, within a few
  degrees. And the end sticks, within reach, to the place on the second
  leg that is as far from the corner as the start is. That place is marked
  with a ring while the pointer is near it. With both legs as long, the
  bend is very nearly an arc of a circle: a right angle with legs of 60 m
  is within 5 cm of a quarter circle of 60 m. With Snap off, or Alt held,
  nothing snaps.
- Shift lets the corner go off the line ahead, as it gives a straight road
  in Curve: the road then leaves at an angle, where the player wants one.
- The end attaches as the end of any road does, so a bend whose second leg
  runs along the traffic of a road joins it as a slip road. The end does
  not turn to run along that road: the corner says how it arrives.
- A bend is a plan like any other (`editor::Plan`), so every check
  that a curve passes applies: too tight, too short, too sharp, too steep,
  in the way, and the budget. It climbs from the level of its start to the
  level picked at its end. Flipped, it runs from the end click to the
  start.
- Undo while drawing takes back the corner first, if one is set and not
  yet built on, then the last piece. The corner is kept in the road tool
  in the sim (`RoadTool`), not in the page, and nothing is kept per road.

### The radius of a bend

A player who builds a cloverleaf wants four loops of the same radius, and a
bend that carries on round the same circle. So the tool shows the radius,
and can keep it.

- The note says how a road bends, in a chip of its own after the length:
  `Radius 60 m, 270°` for an arc, and the radius alone for a bend that is
  no arc. The radius is that of the middle of the road. A plan now holds
  every arc as an arc of a circle, not only one of more than 120°, so the
  radius it says is exact. A straight road says no more than before.
- With Snap on, an arc that carries on from a bend sticks to the circle of
  that bend while the pointer is within half its reach of the circle
  (`BEND_PULL`), on the side that the bend turns to. The end of the road
  is then the place on that circle nearest the pointer. The pull is a share
  of the reach, measured across the road at the pointer, so that the end
  never jumps further from the pointer than it does to a guide line, at any
  zoom. Away from the circle the arc goes through the pointer, as before.
  The circle is worked out from the road that is there each time
  (`Bezier::as_arc`): nothing about a bend is kept on a road.
- The key H holds a radius (`Options::hold`). A road that has a direction
  to leave in is then the arc of that radius: one that carries on from a
  road, or a one-way road started on the side of a road, which leaves
  along its traffic as a slip road wherever the pointer is on that side.
  The pointer picks only the side and how far round, up to 300°. Straight
  ahead the road is straight. A road started on open ground takes no
  notice of the hold, and Shift and Snap off win over it.
- The end of a held arc joins a junction or the side of a road only where
  its circle goes there: where the circle crosses the middle of that road,
  or touches it, within reach of the pointer along the road. Then it is a
  slip road or a junction as for any other road, and a loop that touches a
  road arrives along its traffic. The radius does not give way to make the
  end fit.
- Turned on while a bend is in the preview, the hold takes the radius of
  that bend. At any other time it takes the radius held last, or 30 m the
  first time. It stays on from one road to the next until H turns it off.
- `[` and `]` make the radius held smaller and larger: in steps of 5 m up
  to 50 m, of 10 m up to 200 m and of 25 m beyond, from 10 m to 500 m. The
  tool bar has a toggle for the hold beside Flip and Slip lane. While a
  radius is held it says the radius, with a minus and a plus button beside
  it for a touch screen.
- A road drawn in Bend mode takes no notice of the hold: it goes by its
  corner. Its note says its radius, as that of any bend. H, `[` and `]`
  still turn the hold on and off and change it there, so that it is ready
  for Curve, and the help line names them only in Curve.
- Later steps: joins of two arcs.
