package com.playroadwright

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.maxBusLanes
import com.playroadwright.game.roads.removeRoads
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import java.io.File
import java.util.UUID
import org.junit.Test
import org.robolectric.annotation.Config

// The road tools: the catalogue, the street tool with its pin, ramps,
// one-way roads and divided highways, the road options and the
// bulldozer. Points are in metres on the map.
class RoadPictures : Pictures() {
    @Test fun roadsStreets() = picture("roads-streets") { click("Roads") }

    @Test fun roadsOneWay() = picture("roads-one-way") {
        allTools()
        click("Roads")
        click("One-way")
    }

    @Test fun roadsHighways() = picture("roads-highways") {
        allTools()
        click("Roads")
        click("Highways")
    }

    // A highway the town has not reached shows its lock.
    @Test fun roadsLocked() = picture("roads-locked") {
        click("Roads")
        click("Highways")
    }

    @Test
    @Config(qualifiers = "+land")
    fun roadsLandscape() = picture("roads-landscape") { click("Roads") }

    // The bridge is built. The pin with a plus says where the next street
    // goes on from.
    @Test fun streetContinue() = picture("street-continue") {
        session.street()
        tap(Point(130.0, 400.0))
        tap(Point(370.0, 400.0))
    }

    // A ramp climbs from the ground to level 1, chosen in the height bar
    // at the right of the map.
    @Test fun streetRamp() = picture("street-ramp") {
        allTools()
        session.camera = Camera(540.0, 660.0, 2.0)
        session.street()
        tap(Point(470.0, 680.0))
        click("Level 1")
        aim(Point(590.0, 640.0))
    }

    // A one-way street reversed: its arrows point back to the pin.
    @Test fun oneWayReversed() = picture("one-way-reversed") {
        allTools()
        session.camera = Camera(550.0, 680.0, 2.0)
        session.street(StreetTool.roads[3])
        tap(Point(470.0, 680.0))
        street.options = street.options.copy(flipped = true)
        aim(Point(630.0, 680.0))
    }

    // A divided highway built both ways along its median.
    @Test fun highwayBothWays() = picture("highway-both-ways") {
        allTools()
        session.camera = Camera(260.0, 680.0, 1.6)
        session.street(StreetTool.roads[11], paired = true)
        tap(Point(150.0, 680.0))
        aim(Point(350.0, 660.0))
    }

    @Test fun roadOptions() = picture("road-options") {
        allTools()
        session.street(StreetTool.roads[3])
        tap(Point(470.0, 680.0))
        click("Road options")
    }

    // Before level 5 the height cannot change.
    @Test fun roadOptionsLocked() = picture("road-options-locked") {
        session.street()
        click("Road options")
    }

    @Test
    @Config(qualifiers = "+land")
    fun roadOptionsLandscape() = picture("road-options-landscape") {
        allTools()
        session.street()
        click("Road options")
    }

    // At the largest font size the title, Done and the choices still fit.
    @Test
    @Config(fontScale = 2f)
    fun roadOptionsLargestFont() = picture("road-options-largest-font") {
        session.street()
        click("Road options")
    }

    // A narrow phone at a large font: the bus lane choices and their
    // 44-point rows still fit.
    @Test
    @Config(qualifiers = "w320dp-h640dp-port-xhdpi", fontScale = 2f)
    fun roadOptionsNarrow() = picture("road-options-narrow") {
        allTools()
        session.street(StreetTool.roads.first { it.maxBusLanes > 1u })
        click("Road options")
        // Scroll the sheet to the bus lanes.
        drag(160f, 600f, 160f, 160f)
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp-port-xhdpi", fontScale = 2f)
    fun roadsHighwaysNarrow() = picture("roads-highways-narrow") {
        allTools()
        click("Roads")
        click("Highways")
        // Scroll to the expressway, whose name keeps its word whole.
        drag(160f, 540f, 160f, 420f)
    }

    // The bulldozer slides over the bridge.
    @Test fun bulldozeSliding() = picture("bulldoze-sliding") {
        bridge()
        session.removeRoads()
        aim(Point(250.0, 400.0))
    }

    // The bridge is selected. Remove takes it away.
    @Test fun bulldozeSelected() = picture("bulldoze-selected") {
        bridge()
        session.removeRoads()
        tap(Point(250.0, 400.0))
    }

    @Test fun bulldozeRemoved() = picture("bulldoze-removed") {
        bridge()
        session.removeRoads()
        tap(Point(250.0, 400.0))
        click("Confirm road removal")
    }
}

private val Picture.street: StreetTool get() = session.tool as StreetTool

// River crossing with every road unlocked, as an all-tools copy.
private fun Picture.allTools() {
    val town = Town.open(UUID.randomUUID(), File(System.getProperty("roadwright.assets"), "River.json").readBytes())
    town.game.unlockTools()
    open(town.export())
}

private fun Picture.bridge() {
    session.street()
    tap(Point(130.0, 400.0))
    tap(Point(370.0, 400.0))
}

// A finger lifts here, on the map.
private fun Picture.tap(point: Point) {
    session.touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = true)
    settle()
}

// A finger rests here and has not lifted.
private fun Picture.aim(point: Point) {
    session.touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = false)
    settle()
}
