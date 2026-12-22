package com.playroadwright

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.TrafficTool
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.oneWay
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownStore
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.look
import com.playroadwright.roads.advanced.TrafficPartner
import java.io.File
import java.nio.file.Files
import java.util.UUID
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.StreetShape

// The road edits: the catalogue's modes and Tools tab, each tool on the
// map with its preview and its button, and the road card's actions.
// Points are in metres on the map.
class RoadEditPictures : Pictures() {
    private val Picture.inspection: Inspection get() = model.inspection

    // The card of the street, tapped in its middle.
    private fun Picture.inspectStreet() {
        street()
        inspection.inspect(InspectionRequest.Map(540f, 683f, 8f))
        settle()
    }

    @Test fun roadToolsTab() = picture("road-tools-tab") {
        openRoads()
        click("Tools")
    }

    @Test
    @Config(qualifiers = "+land")
    fun roadToolsLandscape() = picture("road-tools-landscape") {
        openRoads()
        click("Tools")
    }

    @Test
    @Config(fontScale = 2f)
    fun roadToolsLargestFont() = picture("road-tools-largest-font") {
        openRoads()
        click("Tools")
    }

    @Test fun roadModeGrid() = picture("road-mode-grid") {
        openRoads()
        click("Grid")
    }

    @Test fun roadModeParallel() = picture("road-mode-parallel") {
        openRoads()
        click("Parallel")
    }

    @Test
    @Config(qualifiers = "+land")
    fun roadModeLandscape() = picture("road-mode-landscape") {
        openRoads()
        click("Highways")
        click("Grid")
    }

    // Only Draw builds a divided highway both ways, so only Draw offers
    // the choice, as on iOS.
    @Test fun roadModeUpgradeHighways() = picture("road-mode-upgrade-highways") {
        openRoads()
        click("Highways")
        find("Both ways")
        click("Upgrade")
        settle()
        assertTrue("Upgrade offers Both ways", runCatching { find("Both ways") }.isFailure)
    }

    // A wider street previewed over the one there, with its price.
    @Test fun roadUpgrade() = picture("road-upgrade") {
        street()
        session.editRoads(RoadEditMode.UPGRADE, StreetTool.roads[1])
        aim(Point(600.0, 680.0))
    }

    // A tap pinned the junction. The finger moves it and its arms follow.
    @Test fun roadReshape() = picture("road-reshape") {
        street()
        session.street()
        tap(Point(600.0, 600.0))
        tap(Point(600.0, 680.0))
        session.editRoads(RoadEditMode.RESHAPE)
        tap(Point(600.0, 680.0))
        aim(Point(620.0, 700.0))
    }

    // The first side of a grid, with a tick at each cross street.
    @Test fun roadGridGuide() = picture("road-grid-guide") {
        allTools()
        session.camera = Camera(560.0, 640.0, 1.6)
        session.editRoads(RoadEditMode.GRID, block = 64)
        tap(Point(470.0, 680.0))
        tap(Point(660.0, 685.0))
    }

    // Holding on the far side shows the whole grid and its price.
    @Test fun roadGridPreview() = picture("road-grid-preview") {
        allTools()
        session.camera = Camera(560.0, 620.0, 1.4)
        session.editRoads(RoadEditMode.GRID, block = 64)
        tap(Point(470.0, 680.0))
        tap(Point(662.0, 680.0))
        aim(Point(662.0, 560.0))
    }

    @Test fun roadParallel() = picture("road-parallel") {
        street()
        session.camera = Camera(600.0, 640.0, 1.6)
        session.editRoads(RoadEditMode.PARALLEL, spacing = 80)
        tap(Point(590.0, 675.0))
    }

    // The kerb is pinned and the new lane waits for Build. Its marker
    // points away from the road.
    @Test fun roadAddLane() = picture("road-add-lane") {
        street()
        session.editRoads(RoadEditMode.ADD_LANE)
        tap(Point(540.0, 683.0))
        tap(Point(650.0, 683.0))
    }

    // The labelled Undo and Redo keep their place at the largest font,
    // and their names still fit.
    @Test
    @Config(fontScale = 2f)
    fun roadAddLaneLargestFont() = picture("road-add-lane-largest-font") {
        street()
        session.editRoads(RoadEditMode.ADD_LANE)
        tap(Point(540.0, 683.0))
        tap(Point(650.0, 683.0))
    }

    @Test fun roadAddBusLanePin() = picture("road-add-bus-lane-pin") {
        street()
        session.editRoads(RoadEditMode.ADD_BUS)
        tap(Point(540.0, 683.0))
    }

    // A street with one lane each way keeps them: the refusal is in red.
    @Test fun roadRemoveLaneRefused() = picture("road-remove-lane-refused") {
        street()
        session.editRoads(RoadEditMode.REMOVE_LANE)
        tap(Point(600.0, 685.0))
    }

    @Test fun roadBrush() = picture("road-brush") {
        street()
        session.editRoads(RoadEditMode.LARGE_BRUSH)
        tap(Point(600.0, 680.0))
    }

    // The traffic brush has picked the cars near a busy corner.
    @Test fun trafficBrush() = picture("traffic-brush") {
        val store = TownStore(Files.createTempDirectory("roadwright").toFile())
        val town = store.create(StartMap.Classic(ClassicMap.PEAK), "Traffic brush")
        for ((x, y, a, b) in listOf(listOf(215f, 480f, 285f, 480f), listOf(250f, 480f, 250f, 290f))) {
            val road = town.game.previewStreet(x, y, a, b, 6f, StreetShape.Straight)!!
            assertTrue(road.allowed && town.game.buildStreet(road.id))
        }
        val frame = town.game.advance(2100u)
        open(town.export())
        store.directory.deleteRecursively()
        val car = Point(frame.positions[0].toDouble(), frame.positions[1].toDouble())
        session.camera = Camera(car.x, car.y, 2.0)
        session.editRoads(RoadEditMode.CLEAR_TRAFFIC)
        tap(car)
    }

    // Zoomed out, the traffic brush still shows which way a one-way
    // road runs, as every road edit does, before the first stroke.
    @Test fun trafficZoomedOut() = picture("traffic-zoomed-out") {
        street(StreetTool.roads.first { it.oneWay })
        val camera = Camera(600.0, 680.0, 0.5)
        session.camera = camera
        session.editRoads(RoadEditMode.CLEAR_TRAFFIC)
        settle()
        val partner = TrafficPartner(session.tool as TrafficTool)
        partner.read()
        val canvas = object : Canvas(Bitmap.createBitmap(400, 400, Bitmap.Config.ARGB_8888)) {
            var lines = 0
            override fun drawPath(path: Path, paint: Paint) {
                lines++
                super.drawPath(path, paint)
            }
        }
        canvas.look(camera, 400f, 400f)
        partner.draw(canvas, MapShapes(session.map!!, model.lots), MapArtwork(model.lots), camera.zoom.toFloat())
        assertTrue("No one-way arrows", canvas.lines > 0)
    }

    // The card of a street offers its edits above its properties.
    @Test fun inspectRoadActions() = picture("inspect-road-actions") {
        inspectStreet()
        assertNotNull(inspection.inspector.detail)
    }

    @Test
    @Config(qualifiers = "+land")
    fun inspectRoadActionsLandscape() = picture("inspect-road-actions-landscape") {
        inspectStreet()
    }

    @Test fun inspectRoadUpgrade() = picture("inspect-road-upgrade") {
        inspectStreet()
        click("Upgrade")
    }

    // Upgrade from the card: the preview waits for Apply.
    @Test fun inspectRoadUpgradeApply() = picture("inspect-road-upgrade-apply") {
        inspectStreet()
        click("Upgrade")
        click("Avenue")
    }
}

// River crossing with every road unlocked, as an all-tools copy.
private fun Picture.allTools() {
    val town = Town.open(UUID.randomUUID(), File(System.getProperty("roadwright.assets"), "River.json").readBytes())
    town.game.unlockTools()
    open(town.export())
}

// The road catalogue of an all-tools town.
private fun Picture.openRoads() {
    allTools()
    click("Roads")
}

// A street on the empty tiles east of the river, as the Swift checks
// build it, seen from close by.
private fun Picture.street(choice: RoadChoice = StreetTool.roads[0]) {
    allTools()
    session.camera = Camera(600.0, 680.0, 2.0)
    session.street(choice)
    tap(Point(470.0, 680.0))
    tap(Point(750.0, 680.0))
    session.stopDrawing()
    settle()
}

private fun Picture.tap(point: Point) {
    session.touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = true)
    settle()
}

private fun Picture.aim(point: Point) {
    session.touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = false)
    settle()
}
