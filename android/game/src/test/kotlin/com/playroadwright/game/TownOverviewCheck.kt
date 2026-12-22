package com.playroadwright.game

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.mapLayer
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.QueueReview
import com.playroadwright.game.roads.street
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertTrue

// What the town overview reads and what its rows do. Rust tests the words
// and the numbers. Ports checkQueueReview and checkReadings of
// ios/GoalsCheck.swift.
class TownOverviewCheck {
    private suspend fun Checking.open(name: String): Progress {
        val store = store(name)
        store.add(grown("day-12"))
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.settle()
        return progress
    }

    // The town in its evening rush, when a queue stands out.
    private suspend fun Checking.rush(name: String): Progress {
        val progress = open(name)
        progress.session.step(1790)
        progress.session.settle()
        return progress
    }

    // Play on until the town makes a new map by itself.
    private suspend fun Session.grow() {
        val before = map
        repeat(60) { if (map === before) { step(100); settle() } }
        assertNotSame(before, map, "Nothing grew")
    }

    @Test
    fun `growth keeps the queue of the overview and an edit takes it away`() = checking {
        val progress = rush("growth")
        val session = progress.session
        val queue = QueueReview()
        assertNull(progress.current(queue))
        progress.review(queue)
        val first = assertNotNull(progress.current(queue))
        assertTrue(first.title.isNotEmpty() && first.detail.startsWith("At ") && first.idea.isNotEmpty())
        session.grow()
        assertEquals(first, progress.current(queue))
        // It is not read a second time, though the town has moved on.
        progress.review(queue)
        assertEquals(first, progress.current(queue))
        progress.setFreeBuild(true)
        session.settle()
        assertNull(progress.current(queue), "An edit leaves the queue of before")
        progress.review(queue)
        assertNull(progress.current(queue), "The queue came back under the finger")
    }

    // A level makes a new map too, but it is no edit.
    @Test
    fun `a new level keeps the queue`() = checking {
        val progress = rush("level")
        val session = progress.session
        val queue = QueueReview()
        progress.review(queue)
        val held = assertNotNull(progress.current(queue))
        val before = session.map
        val level = session.status!!.level
        repeat(60) { if (session.status!!.level == level) { session.step(100); session.settle() } }
        assertEquals(level + 1u, session.status!!.level)
        assertNotSame(before, session.map)
        assertEquals(held, progress.current(queue))
    }

    @Test
    fun `another town has its own queue`() = checking {
        val progress = rush("another")
        val session = progress.session
        val queue = QueueReview()
        progress.review(queue)
        assertNotNull(progress.current(queue))
        // The same file again, so only the opening tells the towns apart.
        session.load(Source.Import(grown("day-12")))
        session.settle()
        assertNull(progress.current(queue))
        progress.review(queue)
        assertEquals(session.status!!.clock, progress.current(queue)?.clock)
    }

    @Test
    fun `a number shows its layer and the same number hides it`() = checking {
        val progress = open("numbers")
        val session = progress.session
        session.step(1801)
        session.settle()
        val glance = progress.overview()!!.glance
        assertEquals(listOf("Happiness", "Average trip", "On the road", "Jobs filled"), glance.vitals.map { it.title })
        assertEquals(
            listOf(MapLayer.MOOD, MapLayer.FLOW, MapLayer.USAGE, MapLayer.ACCESS), glance.vitals.map { it.layer.mapLayer })
        assertTrue(glance.growth == null && glance.lastDay != null)
        for (vital in glance.vitals) {
            assertTrue(progress.show(vital))
            session.settle()
            assertEquals(vital.layer.mapLayer, progress.layers.shownLayer)
        }
        assertTrue(progress.show(glance.vitals.last()))
        session.settle()
        assertNull(progress.layers.shownLayer)
        // A drawn road needs the map, so the number does nothing.
        session.street()
        assertFalse(progress.show(glance.vitals.first()))
        session.settle()
        assertNull(progress.layers.shownLayer)
    }
}
