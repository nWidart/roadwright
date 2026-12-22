package com.playroadwright

import com.playroadwright.game.junctions.JunctionControl
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import java.time.Duration
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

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
            assertEquals("the sign at $x, $y", 0xfffffef7.toInt(), colour(center.x, center.y))
        }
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

    // A map that follows a car never rests, and must not wait for that.
    @Test fun staysSharpWhileItMoves() = app {
        look("level-100", -765.0, -1700.0, 0.3)
        settle()
        var sharp = 0
        repeat(300) {
            session.camera = session.camera!!.copy(x = -765.0 + 8 * it)
            Picture.frames(Duration.ofMillis(16))
            Thread.sleep(5)
            if (overview!!.showing().sharp) sharp++
        }
        assertTrue("$sharp of 300 frames were sharp", sharp > 150)
    }

    private fun Picture.look(town: String, x: Double, y: Double, zoom: Double) {
        open(playtest(town))
        session.camera = Camera(x, y, zoom)
    }
}
