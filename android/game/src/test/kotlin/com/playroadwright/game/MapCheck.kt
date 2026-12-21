package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.fitting
import com.playroadwright.game.map.moved
import com.playroadwright.game.map.revealing
import com.playroadwright.game.map.viewing
import com.playroadwright.game.map.world
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.TownStore
import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/MapCheck.swift.
class MapCheck {
    @Test
    fun checkMap() = checking {
        val source = TownStore(root).add(river).game.map()
        val frame = MapPaths(source).openingFrame
        val phone = Camera.fitting(frame, Bounds.of(0.0, 0.0, 402.0, 874.0))
        val tablet = Camera.fitting(frame, Bounds.of(0.0, 0.0, 1024.0, 1366.0))
        assertTrue(tablet.zoom > phone.zoom && tablet.zoom > 1.5)
        assertTrue(frame.width * phone.zoom <= 402.001 && frame.height * tablet.zoom <= 1366.001)
        val view = Camera(10.0, 20.0, 2.0)
        val sheet = Bounds.of(0.0, 350.0, 400.0, 300.0)
        val center = Point(200.0, 400.0)
        assertEquals(37.0, view.revealing(Point(0.0, 0.0), sheet, center).y)
        assertEquals(view, view.revealing(Point(10.0, -80.0), sheet, center))
        val side = Bounds.of(450.0, 80.0, 350.0, 210.0)
        val moved = view.revealing(Point(40.0, 20.0), side, Point(400.0, 200.0))
        assertEquals(Camera(27.0, 20.0, 2.0), moved)
        assertEquals(22f, Stroke(Point(0.0, 0.0), 1.0).inspectionReach)
        assertEquals(36f, Stroke(Point(0.0, 0.0), 0.03).inspectionReach)
        assertEquals(3f, Stroke(Point(0.0, 0.0), 8.0).inspectionReach)
        assertEquals(8.0, VehiclePose.body(0.5).width)
        assertEquals(5.0, VehiclePose.body(3.0).width)
        assertEquals(-2.5, VehiclePose.body(0.03).midX)
        // Never enlarge a reduced lot. The lens can exceed the camera's
        // normal zoom limit and must fall back to the original art.
        assertEquals(1, MapPaths.lotScale(0.5))
        assertEquals(3, MapPaths.lotScale(1.01))
        assertEquals(6, MapPaths.lotScale(3.1))
        assertEquals(6, MapPaths.lotScale(6.0))
        assertNull(MapPaths.lotScale(6.01))
        // The centre line can miss the viewport even when the kerb overlaps.
        // Include horizontal and vertical paths with zero height or width.
        var town = source.copy(
            roads = listOf(2f, 10f, 8f, 0f, 0f, 100f, 0f, 2f, 10f, 8f, 0f, 0f, 0f, 100f),
            oneWay = listOf(false, false),
            levels = byteArrayOf(0, 0, 1, 2),
            markingLevels = byteArrayOf(2),
            markings = listOf(2f, 7f, 10f, 0f, 0f, 0f, 100f),
            bridges = listOf(2f, 8f, 20f, 0f, 40f, 0f),
            tiles = listOf(1f, 0f, 0f, 1000f),
            unlocked = listOf(0, 0, 1, 0),
        )
        val map = MapPaths(town)
        assertContentEquals(floatArrayOf(40f, 0f), map.bridges.first().line.takeLast(2).toFloatArray())
        assertEquals(6, map.boundary.size / 4) // No line between the two owned tiles.
        assertEquals(4, map.ends.size) // Different decks at the same coordinate stay distinct.
        town = town.copy(levels = byteArrayOf(0, 0, 0, 0))
        assertEquals(2, MapPaths(town).ends.size)
        assertTrue(map.decks[0].roads == listOf(0) && map.decks[2].roads == listOf(1))
        assertEquals(listOf(0), map.decks[2].markings)
        val horizontal = Bounds.of(40.0, 5.0, 10.0, 10.0)
        val vertical = Bounds.of(5.0, 40.0, 10.0, 10.0)
        assertEquals(1, map.roads.count { it.bounds.intersects(horizontal) })
        assertTrue(map.roads[1].bounds.intersects(vertical))
        assertFalse(map.roads[0].bounds.intersects(vertical))
        assertTrue(map.markings[0].bounds.intersects(Bounds.of(0.8, 10.0, 1.0, 1.0)))
        assertFalse(map.markings[0].bounds.intersects(vertical))
        // The overview includes outlying art, the far bank and unlocked
        // ground even when the roads are all near the origin.
        town = town.copy(
            terrain = listOf(2f, 60f, 2f, 0f, 0f, -3000f, 0f),
            tiles = listOf(1f, 0f, 0f, 1000f),
            unlocked = listOf(0, 5),
            trees = listOf(200f, -5000f, 5f),
            buildings = listOf(7000f, 0f, (PI / 4).toFloat(), 1f, 70f, 50f),
        )
        val replacement = MapPaths(town)
        val overview = replacement.overview
        val corner = Bounds.of(7042.0, 6.0, 1.0, 1.0)
        assertTrue(replacement.lots[0].bounds.intersects(corner))
        assertFalse(replacement.lots[0].bounds.intersects(vertical))
        assertTrue(overview.world.contains(Point(-3035.0, 0.0)))
        assertTrue(overview.world.contains(Point(0.0, 5499.0)))
        assertTrue(overview.world.contains(Point(200.0, -5004.0)))
        assertTrue(overview.world.contains(Point(7042.0, 0.0)))
        assertTrue(maxOf(overview.width, overview.height) <= 2560)
        // A replacement snapshot can reuse the same revision and segment index.
        val roads = town.roads.toMutableList()
        roads[4] = 50f
        roads[6] = 50f
        assertFalse(MapPaths(town.copy(roads = roads)).roads[0].bounds.intersects(horizontal))
        assertTrue(map.roads[0].bounds.intersects(horizontal))
    }

    // Not in the Swift check, where the map view works this out itself.
    @Test
    fun `the map opens fitted and keeps a saved view`() = checking {
        val map = MapPaths(TownStore(root).add(river).game.map())
        val frame = map.openingFrame
        val tiles = map.snapshot.tiles
        // A phone held upright, with a status bar and a navigation bar.
        val safe = Bounds.of(0.0, 40.0, 400.0, 740.0)
        val opened = Camera.viewing(null, frame, tiles, 400.0, 800.0, safe)
        assertTrue(frame.width * opened.zoom <= 400.001 && frame.height * opened.zoom <= 640.001)
        assertEquals(frame.midX, opened.x)
        // The town sits in the middle of the room above the bar.
        val top = 400 + (frame.minY - opened.y) * opened.zoom
        val bottom = 400 + (frame.maxY - opened.y) * opened.zoom
        assertEquals(360.0, (top + bottom) / 2, 0.001)
        assertTrue(top >= 39.999 && bottom <= 680.001)

        // A saved view wins. Its zoom stays inside the limits.
        val saved = Camera(250.0, 400.0, 1.05)
        assertEquals(saved, Camera.viewing(saved, frame, tiles, 400.0, 800.0, safe))
        assertEquals(8.0, Camera.viewing(saved.copy(zoom = 90.0), frame, tiles, 400.0, 800.0, safe).zoom)
        assertEquals(0.03, Camera.viewing(saved.copy(zoom = 0.001), frame, tiles, 400.0, 800.0, safe).zoom)
        // A view lost far from the town is fitted again.
        assertEquals(opened, Camera.viewing(saved.copy(x = 2e6), frame, tiles, 400.0, 800.0, safe))
        // With no town yet, show the first tile.
        val empty = Camera.viewing(null, null, null, 400.0, 800.0, safe)
        assertEquals(Camera(0.0, 0.0, 400.0 / 1040), empty)
    }

    // Not in the Swift check. A line with no points has no box, as a
    // Swift path has a null one, and adds nothing to what holds it.
    @Test
    fun `an empty line adds nothing to the map`() = checking {
        val source = TownStore(root).add(river).game.map()
        val town = source.copy(
            roads = listOf(0f, 10f, 8f),
            oneWay = listOf(false),
            levels = byteArrayOf(0, 0),
            markings = listOf(0f, 2f, 10f),
            markingLevels = byteArrayOf(0),
            terrain = listOf(2f, 60f, 0f),
            bridges = listOf(0f, 8f),
            trees = emptyList(),
            buildings = listOf(1000f, 1000f, 0f, 1f, 20f, 20f),
            tiles = listOf(0f, 0f, 0f, 1000f),
            unlocked = emptyList(),
        )
        val map = MapPaths(town)
        assertEquals(1, map.roads.size)
        assertTrue(map.ends.isEmpty())
        val origin = Bounds.around(0.0, 0.0, 1.0)
        assertFalse(map.roads[0].bounds.intersects(origin))
        assertFalse(map.markings[0].bounds.intersects(origin))
        assertFalse(map.terrain[0].bounds.intersects(origin))
        assertFalse(map.bridges[0].bounds.intersects(origin))
        // Only the building counts, far from the origin.
        assertFalse(map.openingFrame.contains(Point(0.0, 0.0)))
        assertFalse(map.overview.world.contains(Point(0.0, 0.0)))
        assertTrue(map.overview.world.contains(Point(1000.0, 1000.0)))
    }

    // Not in the Swift check, where min and max pass over a NaN.
    @Test
    fun `a frame with no size fits at the closest zoom`() {
        val point = Bounds(5.0, 5.0, 5.0, 5.0)
        assertEquals(Camera(5.0, 5.0, 3.0), Camera.fitting(point, Bounds(0.0, 0.0, 0.0, 0.0)))
        assertEquals(3.0, Camera.fitting(point, Bounds.of(0.0, 0.0, 400.0, 800.0)).zoom)
    }

    @Test
    fun `a pan and a pinch keep the ground under the fingers`() {
        val camera = Camera(250.0, 400.0, 1.05)
        val center = Point(200.0, 400.0)
        // One finger: the ground under it follows it.
        val before = Point(80.0, 300.0)
        val after = Point(140.0, 260.0)
        val ground = camera.world(before, center)
        val panned = camera.moved(before, after, 1.0, center)
        assertEquals(camera.zoom, panned.zoom)
        assertNear(ground, panned.world(after, center))
        // Two fingers: the ground between them stays between them.
        val pinched = camera.moved(before, after, 1.5, center)
        assertEquals(1.05 * 1.5, pinched.zoom, 1e-9)
        assertNear(ground, pinched.world(after, center))
        // The zoom stops at both limits.
        assertEquals(8.0, camera.moved(before, before, 100.0, center).zoom)
        assertEquals(0.03, camera.moved(before, before, 0.0001, center).zoom)
    }

    private fun assertNear(a: Point, b: Point) {
        assertEquals(a.x, b.x, 1e-9)
        assertEquals(a.y, b.y, 1e-9)
    }
}
