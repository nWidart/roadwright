package com.playroadwright.game.scenery

import com.playroadwright.game.Source
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.buildBridge
import com.playroadwright.game.checking
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.river
import com.playroadwright.game.settle
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

class StreetSceneCheck {
    private val plots = readPlotArt(File(System.getProperty("roadwright.assets"), "MapArt/lots.json").readText())
    private val town = Bounds.of(-1000.0, -1000.0, 3000.0, 3000.0)

    private fun length(scenery: Scenery) = scenery.roadside.sumOf { it.shapes.size }

    @Test
    fun `an edit only reads again what it changed`() = checking {
        val session = session(store("Scenery"))
        session.load(Source.Import(river))
        session.settle()
        val before = session.map!!.scenery
        assertTrue(before.country.isNotEmpty() && before.trees.isNotEmpty())
        assertTrue(before.decks.isEmpty())
        val verges = length(before)
        assertEquals(session.map!!.lots.size, before.designs.size)
        session.enqueue { session.commit { it.buildBridge() } }
        session.settle()
        val bridged = session.map!!.scenery
        assertSame(before.country, bridged.country)
        assertNotSame(before.roadside, bridged.roadside)
        assertTrue(length(bridged) > verges, "The bridge has edges and posts")
    }

    @Test
    fun `a map with no change keeps its scenery`() = checking {
        val game = store("Same").add(river).game
        val reader = SceneryReader(game)
        val scenery = reader.read()
        game.advance(20u)
        assertSame(scenery, reader.read())
    }

    @Test
    fun `prepared scenery makes nobody wait`() = checking {
        val scenery = SceneryReader(store("Ready").add(river).game).read()
        assertFalse(scenery.ready)
        scenery.prepare()
        assertTrue(scenery.ready)
        assertTrue(Scenery.NONE.ready)
    }

    @Test
    fun `cars park where the camera looks`() = checking {
        val session = session(store("Parking"))
        val streets = StreetScene(session) { plots }
        session.load(Source.Import(river))
        session.settle()
        // Nobody has looked yet.
        assertNull(streets.look)
        streets.view(town, 1.0)
        session.step(2000)
        session.settle()
        val parked = assertNotNull(streets.look).parked
        assertTrue(parked.positions.isNotEmpty(), "Somebody is home")
        assertEquals(parked.positions.size, parked.motion.size)
        for (i in parked.positions.indices step VehiclePose.STRIDE) {
            val x = parked.positions[i].toDouble()
            val y = parked.positions[i + 1].toDouble()
            assertTrue(session.map!!.lots.any { it.bounds.inset(-6.0, -6.0).contains(Point(x, y)) })
        }
        // Too far away to see a car, then a part of the map with none.
        streets.view(town, 0.1)
        assertNull(streets.look)
        streets.view(Bounds.of(90000.0, 0.0, 10.0, 10.0), 1.0)
        session.settle()
        assertEquals(0, streets.look!!.parked.positions.size)
    }
}
