package com.playroadwright

import android.content.ComponentCallbacks2
import android.graphics.Canvas
import android.graphics.Color
import androidx.core.graphics.createBitmap
import com.playroadwright.game.Source
import com.playroadwright.game.junctions.JunctionControl
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.OverviewView
import com.playroadwright.map.paint
import java.time.Duration
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.coroutines.CoroutineContext
import kotlin.math.hypot
import kotlinx.coroutines.CoroutineDispatcher
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// The flat map's own art, one place for each thing it paints: land and
// water, a street up close, raised roads with traffic over and under them,
// people at a bus stop, and the arrows a road tool shows.
class MapArtPictures : Pictures() {
    @Test fun mountain() = picture("map-mountain") { look("level-5", 1832.0, -1048.0, 0.8) }

    @Test fun lake() = picture("map-lake") { look("level-25", 865.0, -895.0, 0.8) }

    @Test fun field() = picture("map-field") { look("level-18", 337.0, -411.0, 1.0) }

    @Test fun bridge() = picture("map-bridge") {
        open(playtest("level-25"))
        // The first point of the first bridge over water.
        val (x, y) = session.map!!.snapshot.bridges.drop(2)
        session.camera = Camera(x.toDouble(), y.toDouble(), 3.0)
    }

    @Test fun asphalt() = picture("map-asphalt") { look("level-100", -765.0, -1700.0, 7.0) }

    // The town's junction of two motorways, with traffic on both levels.
    @Test fun raised() = picture("map-raised") {
        open(playtest("level-100"))
        step(100)
        assertTrue(session.status!!.raised.isNotEmpty())
        session.camera = Camera(-795.0, -1185.0, 2.0)
    }

    @Test fun directions() = picture("map-directions") {
        look("level-100", -795.0, -1185.0, 1.2)
        session.street()
    }

    // The signs of a raised junction lie over its roads.
    @Test fun raisedSigns() = picture("map-raised-signs") {
        look("level-100", -795.0, -1185.0, 2.6)
        val (x, y) = giveWays().minBy { (x, y, height) -> if (height < 0.5) 1e9 else hypot(x + 795, y + 1185) }
        session.camera = Camera(x, y, 5.0)
    }

    // Where a slip road joins its motorway on the ground.
    @Test fun slipSigns() = picture("map-slip-signs") {
        open(playtest("level-100"))
        val motorways = session.map!!.roads.filter { it.speed > 30 && it.from == 0 && it.to == 0 }
        val (x, y) = giveWays().filter { it.third == 0.0 }.minBy { (x, y) ->
            motorways.minOf { road -> road.line.toList().chunked(2).minOf { (u, v) -> hypot(u - x, v - y) } }
        }
        session.camera = Camera(x, y, 5.0)
    }

    // A raised road that hides its signs would hide who must give way.
    @Test fun signsLieOverRaisedRoads() = app {
        open(playtest("level-100"))
        val raised = giveWays().filter { (_, _, height) -> height > 0.5 }
        assertTrue(raised.isNotEmpty())
        val center = middle()
        for ((x, y) in raised.take(4)) {
            session.camera = Camera(x, y, 6.0)
            settle()
            // The middle of the sign is white, on a screen that has only
            // whole pixels.
            assertEquals("the sign at $x, $y", Color.WHITE, colour(center.x, center.y))
        }
    }

    // Android asks for memory back while the map of a new town is painted.
    // That map must still come.
    @Test fun paintsTheTownWhenMemoryIsShort() = app {
        val before = session.map
        session.load(Source.Import(playtest("level-25")))
        Picture.run("the next town") { !session.loading && session.map !== before }
        repeat(40) {
            overview!!.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW)
            Picture.frames(Duration.ofMillis(16))
            Thread.sleep(5)
        }
        settle()
        assertSame(session.map, overview!!.showing().paths)
    }

    // After such a call the sharp pictures go, and come back on their own.
    @Test fun turnsSharpAgainAfterMemoryWasShort() = app {
        look("level-25", 865.0, -895.0, 3.0)
        settle()
        val overview = overview!!
        assertTrue(overview.showing().sharp)
        overview.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW)
        assertEquals(0L, overview.pictureBytes().second)
        assertTrue(overview.pictureBytes().first > 0)
        Picture.run("the map to turn sharp") { overview.showing().sharp }
    }

    // A second edit comes while the map still shows the one before the
    // first. A picture of the old map must not take the new roads away.
    @Test fun newRoadsStayUntilThePicturesHaveThem() = app {
        // A big town, so that its paths take longer than a frame.
        look("level-100", -765.0, -1800.0, 1.0)
        session.street()
        settle()
        val before = session.map
        for (x in listOf(-805.0, -725.0)) session.touch(Stroke(Point(x, -1800.0), 1.0), ended = true)
        Picture.run("the new road") { session.map !== before }
        // The paths of the new map are now on their way from another thread.
        // They arrive on this one, so not before the next frame.
        map.refresh()
        assertTrue(map.showsNewRoads)
        overview!!.changed()
        assertTrue(map.showsNewRoads)
        settle()
        assertFalse(map.showsNewRoads)
    }

    // The sharpest phone screens leave a picture little room to pan. Each
    // must still last for more than one step of the camera.
    @Test
    @Config(qualifiers = "w412dp-h892dp-560dpi")
    fun panPaintsNowAndThen() = app {
        look("level-25", 865.0, -895.0, 2.0)
        settle()
        val first = overview!!.painted
        repeat(12) {
            session.camera = session.camera!!.copy(x = 865.0 + it)
            settle()
            assertTrue(overview!!.showing().sharp)
        }
        val painted = overview!!.painted - first
        assertTrue("$painted pictures for 12 steps", painted <= 3)
    }

    // The biggest screens show the map as sharply as they can.
    @Test
    @Config(qualifiers = "w1920dp-h1080dp-land-xhdpi")
    fun sharpOnABigScreen() = app {
        look("level-25", 865.0, -895.0, 2.0)
        settle()
        assertEquals(3840 to 2160, overview!!.width to overview!!.height)
        assertTrue(overview!!.showing().sharp)
    }

    // Show how busy the roads are, and ring one road that is raised.
    private fun Picture.ringRaisedRoad() {
        open(playtest("level-100"))
        val layers = model.progress.layers
        layers.showLayer(MapLayer.CONGESTION)
        settle()
        layers.filterLayer(0)
        settle()
        repeat(200) {
            layers.findNext(400.0, 800.0)
            settle()
            val shown = layers.overlay!!
            if (shown.geometry.decks.drop(1).any { shown.selected in it }) return
        }
        error("No raised road to ring")
    }

    @Test fun findNextRingsRaisedRoads() = app {
        ringRaisedRoad()
        val center = middle()
        // The ring is white, two points wide.
        for ((x, y) in listOf(16.0 to 0.0, -16.0 to 0.0, 0.0 to 16.0, 0.0 to -16.0)) {
            assertEquals("the ring at $x, $y", 0xffffffff.toInt(), colour(center.x + x, center.y + y))
        }
    }

    // The magnifier shows a map layer on each deck, over that deck and
    // under the next.
    @Test fun lensShowsTheLayerOnRaisedRoads() = app {
        ringRaisedRoad()
        session.street()
        val seen = mutableListOf<Int>()
        val center = middle()
        hold(center.x.toFloat(), center.y.toFloat()) {
            take("layers-lens-raised")
            val draw = scene.layer!!
            scene.layer = { canvas, level, zoom ->
                seen += level
                draw(canvas, level, zoom)
            }
            colour(center.x, center.y)
        }
        assertEquals(listOf(0) + session.map!!.scenery.decks.map { it.level.toInt() }, seen)
    }

    // Which way lanes go lies under the map layer, as in the web game.
    @Test fun layerOverDirections() = picture("map-directions-layer") {
        open(playtest("level-100"))
        model.progress.layers.showLayer(MapLayer.CONGESTION)
        session.camera = Camera(-795.0, -1185.0, 1.2)
        session.street()
    }

    // x, y and height of each give-way sign.
    private fun Picture.giveWays(): List<Triple<Double, Double, Double>> =
        session.map!!.signs.toList().chunked(JunctionControl.STRIDE).filter { it[0].toInt() == 4 }
            .map { Triple(it[1].toDouble(), it[2].toDouble(), it[4].toDouble()) }

    // Where the camera looks, in points on the screen.
    private fun Picture.middle(): Point {
        val density = activity.resources.displayMetrics.density.toDouble()
        val at = IntArray(2).also(overview!!::getLocationInWindow)
        return Point((at[0] + overview!!.width / 2.0) / density, (at[1] + overview!!.height / 2.0) / density)
    }

    @Test fun shelter() = picture("map-shelter") {
        open(playtest("level-25"))
        session.camera = Camera(736.0, 1300.0, 6.0)
        // Wait for the hour that somebody comes to the stop.
        repeat(24) { if (model.streets.look?.queues.orEmpty().none { it > 0u }) step(100) }
        assertTrue(model.streets.look!!.queues.any { it > 0u })
    }

    // Paints a picture only when the frame comes for it, so that the speed
    // of this machine does not matter.
    private class SlowPainter : CoroutineDispatcher() {
        private val tasks = ConcurrentLinkedQueue<Runnable>()
        private var waited = 0

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            tasks += block
        }

        // A slow phone paints one picture for about six frames.
        fun frame(map: OverviewView) {
            if (tasks.isEmpty() || ++waited < 6) return
            waited = 0
            val before = map.painted
            while (map.painted == before) (tasks.poll() ?: break).run()
        }
    }

    // Move the map by `step` metres in each of so many frames, and count the
    // frames that show it sharply.
    private fun Picture.pan(painter: SlowPainter, step: Double, frames: Int = 300): Int {
        val from = session.camera!!
        overview!!.workers = painter
        return (1..frames).count {
            session.camera = from.copy(x = from.x + step * it)
            Picture.frames(Duration.ofMillis(16))
            painter.frame(overview!!)
            overview!!.showing().sharp
        }
    }

    // A map that follows a car never rests, and must not wait for that.
    @Test fun staysSharpWhileItMoves() = app {
        look("level-100", -765.0, -1700.0, 0.3)
        settle()
        val sharp = pan(SlowPainter(), 8.0)
        assertTrue("$sharp of 300 frames were sharp", sharp > 150)
    }

    // Lay a road on open land, up to where the map begins to paint it.
    private fun Picture.buildRoad(painter: CoroutineDispatcher? = null) {
        val camera = session.camera!!
        session.street()
        settle()
        painter?.let { overview!!.workers = it }
        val before = session.map
        for (x in listOf(-40.0, 40.0)) {
            session.touch(Stroke(Point(camera.x + x, camera.y), camera.zoom), ended = true)
        }
        Picture.run("the new road") { session.map !== before && overview!!.busy }
        session.stopDrawing()
    }

    // The same right after an edit. The picture of what is on screen comes
    // first, but it must not come again for every step of the camera.
    @Test
    @Config(qualifiers = "w412dp-h892dp-560dpi")
    fun staysSharpWhileItMovesAfterAnEdit() = app {
        look("level-100", -765.0, -1800.0, 2.0)
        settle()
        val painter = SlowPainter()
        buildRoad(painter)
        val first = overview!!.painted
        pan(painter, 0.5, frames = 30)
        assertTrue("no picture of the town after ${overview!!.painted - first} others", overview!!.showsTown(session.map))
        val sharp = pan(painter, 0.5)
        assertTrue("$sharp of 300 frames were sharp", sharp > 280)
    }

    // At rest the map paints some room around the screen, also after an
    // edit, so that the next pan starts sharp.
    @Test fun paintsRoomToPanAfterAnEdit() = app {
        look("level-100", -765.0, -1800.0, 2.0)
        fun pan() {
            settle()
            session.camera = session.camera!!.copy(x = session.camera!!.x + 2)
            Picture.frames(Duration.ofMillis(16))
            assertTrue(overview!!.showing().sharp)
        }
        pan()
        buildRoad()
        pan()
    }

    // The magnifier shows what stands on the streets too.
    @Test fun lensShowsParkedCarsAndShelters() = app {
        open(playtest("level-25"))
        session.camera = Camera(736.0, 1300.0, 3.0)
        settle()
        val look = model.streets.look!!
        val shelter = look.shelters.minBy { hypot(it.kerbX - 736.0, it.kerbY - 1300.0) }
        val (x, y) = look.parked.positions
        val kind = model.lots.map.vehicles.kinds[look.parked.positions[4].toInt()]
        val body = kind.looks[look.parked.positions[3].toInt() % kind.looks.size].coats.map { it.fill }
        for ((at, colours) in listOf(
            Point(shelter.kerbX.toDouble(), shelter.kerbY.toDouble()) to model.lots.map.shelters.coats.map { it.fill },
            Point(x.toDouble(), y.toDouble()) to body,
        )) {
            session.camera = Camera(at.x, at.y, 6.0)
            session.street()
            val center = middle()
            hold(center.x.toFloat(), center.y.toFloat()) {
                // The first draw asks for the sprites.
                seen()
                settle()
                val seen = seen()
                val most = colours.filterNotNull().maxOf { colour -> seen.count { it == paint(colour) } }
                assertTrue("$most pixels of $colours", most > 200)
            }
            session.stopDrawing()
        }
    }

    // The colours of the magnifier, without the map under it.
    private fun Picture.seen(): IntArray {
        val picture = createBitmap(scene.width, scene.height)
        scene.draw(Canvas(picture))
        return IntArray(picture.width * picture.height).also {
            picture.getPixels(it, 0, picture.width, 0, 0, picture.width, picture.height)
        }
    }

    private fun Picture.look(town: String, x: Double, y: Double, zoom: Double) {
        open(playtest(town))
        session.camera = Camera(x, y, zoom)
    }
}
