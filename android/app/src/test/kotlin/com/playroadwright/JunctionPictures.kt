package com.playroadwright

import androidx.compose.ui.semantics.SemanticsActions
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.direction
import com.playroadwright.game.junctions.entries
import com.playroadwright.game.junctions.exits
import com.playroadwright.game.junctions.label
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.progression.OverviewTop
import com.playroadwright.progression.showOverview
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.JunctionLane

// The junction tool: the rings on the map and the junction panel with its
// tabs. The bridge of River crossing makes a junction at each end. Points
// are in metres on the map.
class JunctionPictures : Pictures() {
    // Every junction has a yellow ring.
    @Test fun junctionsRings() = picture("junctions-rings") {
        junctions()
    }

    // The ring under the sliding finger turns white.
    @Test fun junctionsSliding() = picture("junctions-sliding") {
        junctions()
        session.touch(Stroke(WEST, session.camera?.zoom ?: 1.0), ended = false)
        settle()
    }

    // The Signs tab: the west end of the bridge, where the river road
    // gives way.
    @Test fun junctionSigns() = picture("junction-signs") { pick() }

    @Test
    @Config(qualifiers = "+land")
    fun junctionSignsLandscape() = picture("junction-signs-landscape") { pick() }

    @Test
    @Config(fontScale = 2f)
    fun junctionSignsLargestFont() = picture("junction-signs-largest-font") { pick() }

    // The map moves to show the junction above its panel, or beside it.
    @Test
    @Config(qualifiers = "w411dp-h891dp-port-xxhdpi")
    fun junctionSight() = picture("junction-sight") {
        pick()
        assertTrue(ringShows(411.0, 891.0))
        val view = session.camera
        // It moves once, and not again for a higher tab.
        click("Lights")
        click("Traffic lights")
        assertEquals(view, session.camera)
    }

    @Test
    @Config(qualifiers = "w891dp-h411dp-land-xxhdpi")
    fun junctionSightLandscape() = picture("junction-sight-landscape") {
        pick()
        assertTrue(ringShows(891.0, 411.0))
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-land-xhdpi")
    fun junctionSightTablet() = picture("junction-sight-tablet") {
        pick()
        assertTrue(ringShows(1280.0, 800.0))
    }

    // A stop sign on one road, and the button that resets the junction.
    @Test fun junctionStop() = picture("junction-stop") {
        pick()
        click("Stop")
    }

    @Test fun junctionLightsOff() = picture("junction-lights-off") {
        pick()
        click("Lights")
    }

    // The first phase of the automatic lights.
    @Test fun junctionLights() = picture("junction-lights") {
        pick()
        click("Lights")
        click("Traffic lights")
    }

    // The second phase, after the scroll to its lanes and its order.
    @Test fun junctionPhase() = picture("junction-phase") {
        pick()
        click("Lights")
        click("Traffic lights")
        click("Phase 2")
        drag(200f, 700f, 200f, 300f)
    }

    // What was measured, and what it was before the player gave more green.
    @Test fun junctionLightsMeasured() = picture("junction-lights-measured") { measured() }

    @Test
    @Config(fontScale = 2f)
    fun junctionLightsLargestFont() = picture("junction-lights-measured-largest-font") { measured() }

    @Test
    @Config(qualifiers = "+land")
    fun junctionLightsLandscape() = picture("junction-lights-landscape") {
        pick()
        click("Lights")
        click("Traffic lights")
    }

    // A turn that the rules leave out: Signs says so and leads to Lanes,
    // where a tap on the dashed way out allows it.
    @Test fun junctionNoTurn() = app {
        // A street that leaves the river road at a sharp angle.
        session.street()
        for (end in listOf(WEST, Point(193.0, 535.0))) {
            session.touch(Stroke(end, 1.0), ended = true)
            settle()
        }
        session.stopDrawing()
        session.camera = Camera(180.0, 400.0, 2.5)
        click("Junctions")
        session.touch(Stroke(WEST, 1.0), ended = true)
        settle()
        tool.change(JunctionEdit.Reset)
        settle()
        assertTrue(tool.panel!!.state, tool.panel!!.state.startsWith("No automatic turn"))
        val words = tool.panel!!.state
        take("junction-no-turn")
        click(words)
        settle()
        val junction = tool.panel!!
        val lane = junction.entries.first { lane -> junction.exits.any { it.id !in lane.exits } }
        tap(lane)
        take("junction-no-turn-lanes")
    }

    private fun Picture.tap(lane: JunctionLane) = middle("From ${lane.label}").let { (x, y) -> tap(x, y) }

    // A tap on the plan joins the chosen lane to a way out and cuts it off
    // again, also while the town goes on behind the panel.
    @Test fun `a tap on a way out changes the lane`() = app {
        pick()
        click("Lanes")
        val north = tool.panel!!.entries.first { it.direction == "North" }
        val south = tool.panel!!.entries.first { it.direction == "South" }
        val out = tool.panel!!.exits.first { it.road == north.road }
        fun joined() = out.id in tool.panel!!.entries.first { it.id == north.id }.exits
        tap(north)
        assertTrue(joined())
        // The road north has its way out over the lane that comes in from
        // the south.
        val x = middle("From ${south.label}").first
        val y = middle("From ${north.label}").second
        tap(x, y)
        settle()
        assertFalse(joined())
        session.playing = true
        tap(x, y)
        settle()
        assertTrue(joined())
        session.playing = false
    }

    // A phase step tapped while the panel is busy, here with Undo, is
    // dropped and leaves the chosen phase where it was.
    @Test fun junctionPhaseBusy() = picture("junction-phase-busy") {
        pick()
        click("Lights")
        click("Traffic lights")
        find("Longer phase").second.config[SemanticsActions.OnClick].action!!()
        settle()
        session.undo()
        assertTrue(tool.busy)
        find("Move phase later").second.config[SemanticsActions.OnClick].action!!()
        settle()
        find(tool.panel!!.phases[0].name)
    }

    // With lights on, the Signs tab offers to turn them off.
    @Test fun junctionSignsLit() = picture("junction-signs-lit") {
        pick()
        tool.change(JunctionEdit.Lights(true))
        settle()
    }

    @Test fun junctionLanes() = picture("junction-lanes") {
        pick()
        click("Lanes")
    }

    // The last way out of a lane cannot go.
    @Test fun junctionLanesRefused() = picture("junction-lanes-refused") {
        pick()
        click("Lanes")
        val lane = tool.panel!!.lanes.first { it.incoming && it.exits.size >= 2 }
        for (exit in lane.exits) {
            tool.change(JunctionEdit.Link(lane.id, exit))
            settle()
        }
    }

    @Test fun junctionReset() = picture("junction-reset") {
        pick()
        click("Stop")
        drag(200f, 700f, 200f, 400f)
        click("Reset junction")
    }

    // A queue in the town overview, with the button that opens its junction.
    @Test fun junctionQueue() = picture("junction-queue") { queue() }

    // The junction of the queue, centred on the map under its panel, as on
    // iOS.
    @Test fun junctionFromQueue() = picture("junction-from-queue") {
        queue()
        click("Junction lanes")
    }

    // The level 18 playtest has a queue at the west end of town after a
    // day and a half.
    private fun Picture.queue() {
        open(playtest("level-18"))
        step(1800)
        model.progress.daily = null
        showOverview(model.progress, model.sheets, OverviewTop.QUEUE)
        Picture.run("the queue to show") { runCatching { find("Junction lanes") }.isSuccess }
        settle()
    }
}

private val WEST = Point(130.0, 400.0)

private val Picture.tool: JunctionTool get() = session.tool as JunctionTool

// The bridge, then the junction tool, close in on its west end.
private fun Picture.junctions() {
    session.street()
    for (end in listOf(WEST, Point(370.0, 400.0))) {
        session.touch(Stroke(end, session.camera?.zoom ?: 1.0), ended = true)
        settle()
    }
    session.stopDrawing()
    session.camera = Camera(180.0, 400.0, 2.5)
    click("Junctions")
}

// The panel of the west end of the bridge.
private fun Picture.pick() {
    junctions()
    session.touch(Stroke(WEST, session.camera?.zoom ?: 1.0), ended = true)
    settle()
}

// The worst junction of a busy town, with new lights and then more green.
internal fun Picture.measureLights() {
    open(playtest("level-18"))
    step(250)
    val worst = model.study.marks.rings.first()
    val at = Point(worst.x.toDouble(), worst.y.toDouble())
    session.camera = Camera(at.x, at.y, 1.5)
    click("Junctions")
    session.touch(Stroke(at, 1.5), ended = true)
    settle()
    click("Lights")
    if (!tool.panel!!.lit) click("Traffic lights")
    step(900)
    assertTrue(tool.change(JunctionEdit.Green(0u, tool.panel!!.phases[0].seconds + 2u)))
    settle()
    step(100)
    assertTrue(tool.lights!!.phases[0].before.isNotEmpty())
}

private fun Picture.measured() {
    measureLights()
    drag(200f, 700f, 200f, 100f)
    drag(200f, 700f, 200f, 100f)
}

// The ring of the picked junction, with the screen around it, in points.
private fun Picture.ringShows(width: Double, height: Double): Boolean {
    val camera = session.camera!!
    val x = width / 2 + (WEST.x - camera.x) * camera.zoom
    val y = height / 2 + (WEST.y - camera.y) * camera.zoom
    val sheet = (session.tool as JunctionTool).sheet!!
    return x > 18 && y > 70 && x < width - 18 && (y + 18 < sheet.minY || x + 18 < sheet.minX)
}
