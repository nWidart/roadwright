package com.playroadwright

import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import java.time.Duration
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
