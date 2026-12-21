package com.playroadwright

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.highways.RampMode
import com.playroadwright.game.roads.highways.beginRamp
import com.playroadwright.game.roads.highways.roundaboutSlips
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import java.io.File
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.StreetShape

// The highway tools and the layouts: the Layouts tab and the highway
// links of the road catalogue, the Layouts tab of the junction panel,
// exits and entrances, roundabouts, interchanges, turn lanes and
// roundabout slips. Points are in metres on the map.
class HighwayPictures : Pictures() {
    @Test fun layoutsRoundabouts() = picture("layouts-roundabouts") {
        click("Roads")
        click("Layouts")
    }

    // Edit junctions, beside the hint, opens the junction tool and its
    // rings.
    @Test fun layoutsEditJunctions() = picture("layouts-edit-junctions") {
        crossroads()
        click("Roads")
        click("Layouts")
        click("Edit junctions")
        assertTrue(session.tool is JunctionTool)
    }

    // Before level 5 an interchange can only be previewed.
    @Test fun layoutsInterchangesLocked() = picture("layouts-interchanges-locked") {
        click("Roads")
        click("Layouts")
        click("Interchanges")
    }

    // With the slip road open, the Tools tab starts with the exit and
    // entrance cards and shows Roundabout slips before Clear traffic.
    @Test fun roadToolsHighways() = picture("road-tools-highways") {
        allTools()
        click("Roads")
        click("Tools")
    }

    @Test fun layoutsTurnLanes() = picture("layouts-turn-lanes") {
        allTools()
        click("Roads")
        click("Layouts")
        click("Turn lanes")
    }

    @Test
    @Config(qualifiers = "+land")
    fun layoutsLandscape() = picture("layouts-landscape") {
        allTools()
        click("Roads")
        click("Layouts")
        click("Interchanges")
    }

    // The Highways tab links to the exits, the slip road and the
    // interchanges.
    @Test fun highwayLinks() = picture("highway-links") {
        allTools()
        click("Roads")
        click("Highways")
    }

    // A roundabout on open ground, released, with Build on.
    @Test fun layoutRoundabout() = picture("layout-roundabout") {
        session.camera = Camera(150.0, 260.0, 2.0)
        session.chooseLayout(LayoutTool.choices[1])
        tap(Point(130.0, 230.0))
    }

    // In the river: red, and the line above the bar says why.
    @Test fun layoutRefused() = picture("layout-refused") {
        session.camera = Camera(250.0, 400.0, 2.0)
        session.chooseLayout(LayoutTool.choices[0])
        tap(Point(250.0, 400.0))
    }

    // A diamond turned by a drag, with the rotation menu open.
    @Test fun interchangeRotation() = picture("interchange-rotation") {
        highways()
        session.camera = Camera(610.0, 300.0, 0.9)
        session.chooseLayout(LayoutTool.choices[3])
        session.touch(Stroke(Point(610.0, 330.0), 0.9).moved(Point(700.0, 360.0)), ended = true)
        settle()
        click("Rotate interchange")
    }

    // A finger that lifts over the bar resets the angle of an interchange,
    // as on iOS. Pictures sends one finger only, so the second finger that
    // keeps the angle is checked in LayoutCheck.
    @Test fun interchangeAngleOverBar() = app {
        allTools()
        session.camera = Camera(610.0, 200.0, 0.9)
        session.chooseLayout(LayoutTool.choices[3])
        settle()
        val tool = session.tool as LayoutTool
        drag(206f, 400f, 286f, 450f)
        assertNotEquals(0, tool.degrees)
        val (view, node) = find("Build")
        val at = IntArray(2).also(view::getLocationOnScreen)
        val density = activity.resources.displayMetrics.density
        val bar = node.boundsInRoot.center
        drag(206f, 400f, (at[0] + bar.x) / density, (at[1] + bar.y) / density)
        assertEquals(0, tool.degrees)
    }

    // A diamond lined up with the motorway joins its through lanes.
    @Test fun interchangeOnHighway() = picture("interchange-on-highway") {
        highways()
        session.camera = Camera(610.0, 680.0, 0.9)
        session.chooseLayout(LayoutTool.choices[3])
        tap(Point(610.0, 680.0))
    }

    // Before level 5 a diamond shows where it would go and why it waits.
    @Test fun interchangeLocked() = picture("interchange-locked") {
        session.camera = Camera(610.0, 200.0, 0.9)
        session.chooseLayout(LayoutTool.choices[3], previewOnly = true)
        tap(Point(610.0, 200.0))
    }

    // Yellow stripes show the new left-turn lanes.
    @Test fun turnLanes() = picture("turn-lanes") {
        allTools()
        session.camera = Camera(560.0, 680.0, 3.0)
        street(Point(470.0, 680.0), Point(750.0, 680.0))
        session.chooseLayout(LayoutTool.choices.first { it.turn == 0u })
        tap(Point(560.0, 681.0))
    }

    // Add exit picks the kerb, suggests the first curve and connects to
    // the town road below.
    @Test fun rampExit() = picture("ramp-exit") {
        highways()
        session.camera = Camera(470.0, 710.0, 2.0)
        session.beginRamp(RampMode.EXIT)
        tap(Point(400.0, 680.0))
        tap(Point(520.0, 740.0))
    }

    // Kerbs that take a ramp are green, with arrows the way traffic runs.
    @Test fun rampKerbs() = picture("ramp-kerbs") {
        highways()
        session.camera = Camera(610.0, 700.0, 1.2)
        session.beginRamp(RampMode.ENTRANCE)
    }

    // An entrance aimed the wrong way: red, with the reason.
    @Test fun rampRefused() = picture("ramp-refused") {
        highways()
        session.camera = Camera(470.0, 680.0, 2.0)
        session.beginRamp(RampMode.EXIT)
        tap(Point(400.0, 680.0))
        tap(Point(370.0, 755.0))
    }

    // An inspected motorway offers an exit and an entrance.
    @Test fun inspectHighway() = picture("inspect-highway") {
        highways()
        session.camera = Camera(400.0, 700.0, 1.6)
        val inspection: Inspection = model.inspection
        inspection.inspect(InspectionRequest.Map(400f, 680f, 8f))
        settle()
        assertNotNull(inspection.inspector.detail)
        inspection.inspector = inspection.inspector.copy(expanded = true)
        settle()
    }

    // Matching slips round a small roundabout.
    @Test fun roundaboutSlips() = picture("roundabout-slips") {
        roundabout()
        session.roundaboutSlips()
        tap(Point(610.0, 680.0))
    }

    // The Layouts tab of the junction panel on a crossroads: turn lanes and
    // the roundabouts, which preview on the junction.
    @Test fun junctionLayouts() = picture("junction-layouts") { junctionLayouts() }

    @Test
    @Config(fontScale = 2f)
    fun junctionLayoutsLargestFont() = picture("junction-layouts-largest-font") { junctionLayouts() }

    // On a ring entry, the Layouts tab offers its slips.
    @Test fun junctionLayoutsRing() = picture("junction-layouts-ring") {
        roundabout()
        session.stopDrawing()
        click("Junctions")
        tap(Point(592.0, 680.0))
        click("Layouts")
    }

    // New layouts in the junction tool's bar opens the road catalogue on
    // its Layouts tab.
    @Test fun junctionNewLayouts() = picture("junction-new-layouts") {
        crossroads()
        click("Junctions")
        click("New layouts")
        find("Edit junctions")
    }

    // A roundabout card previews on the junction in place of the panel.
    @Test fun junctionLayoutPreview() = picture("junction-layout-preview") {
        junctionLayouts()
        click(LayoutTool.choices[0].name)
    }

    private fun Picture.junctionLayouts() {
        crossroads()
        click("Junctions")
        tap(Point(610.0, 680.0))
        click("Layouts")
    }

    // Two streets that cross at (610, 680), close in.
    private fun Picture.crossroads() {
        allTools()
        session.camera = Camera(610.0, 680.0, 2.4)
        street(Point(470.0, 680.0), Point(750.0, 680.0))
        street(Point(610.0, 600.0), Point(610.0, 760.0))
    }

    // A small roundabout built on the crossroads.
    private fun Picture.roundabout() {
        crossroads()
        session.chooseLayout(LayoutTool.choices[0])
        tap(Point(610.0, 680.0))
        session.buildLayout()
        settle()
    }
}

private fun Picture.allTools(build: Town.() -> Unit = {}) {
    val town = Town.open(UUID.randomUUID(), File(System.getProperty("roadwright.assets"), "River.json").readBytes())
    town.game.unlockTools()
    town.build()
    open(town.export())
}

// River crossing with every tool and free roads, a motorway east of the
// river and a town road beside it, as the Swift highway check builds them.
private fun Picture.highways() = allTools {
    game.setFreeBuild(true)
    fun road(name: String, ax: Float, ay: Float, bx: Float, by: Float) {
        assertTrue(game.selectRoad(StreetTool.roads.first { it.name == name }.index, false))
        val plan = game.previewStreet(ax, ay, bx, by, 12f, StreetShape.Straight)!!
        assertTrue(plan.note, plan.allowed && game.buildStreet(plan.id))
    }
    road("Motorway", 320f, 680f, 900f, 680f)
    road(StreetTool.roads[0].name, 520f, 740f, 700f, 740f)
}

private fun Picture.street(from: Point, to: Point) {
    session.street()
    tap(from)
    tap(to)
    session.stopDrawing()
    settle()
}

private fun Picture.tap(point: Point) {
    session.touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = true)
    settle()
}
