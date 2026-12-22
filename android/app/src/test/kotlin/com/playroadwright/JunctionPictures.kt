package com.playroadwright

import androidx.compose.ui.semantics.SemanticsActions
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.progression.OverviewTop
import com.playroadwright.progression.showOverview
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.JunctionEdit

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

    // A phase step tapped while the panel is busy, here with Undo, is
    // dropped and leaves the chosen phase where it was.
    @Test fun junctionPhaseBusy() = picture("junction-phase-busy") {
        pick()
        click("Lights")
        click("Traffic lights")
        click("Longer phase")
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
        showOverview(model.progress, model.sheets, OverviewTop.TRAFFIC)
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
