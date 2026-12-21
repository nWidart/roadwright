package com.playroadwright.game

import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.canBuildLayout
import com.playroadwright.game.roads.layoutPreview
import com.playroadwright.game.roads.street
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports the parallel half of ios/ParallelAndTurnCheck.swift. The turn
// lanes come with the layouts.
class ParallelAndTurnCheck {
    @Test
    fun checkParallel() = checking {
        val store = store("Parallel")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()

        fun tap(x: Double, y: Double) = session.touch(Stroke(Point(x, y), 2.0), ended = true)

        suspend fun confirm() {
            val before = session.map!!.snapshot.roads
            val money = session.status!!.budget
            val draft = session.layoutPreview!!
            assertTrue(session.canBuildLayout && draft.cost > 0, draft.note)
            session.buildLayout()
            session.buildLayout()
            session.settle()
            val after = session.map!!.snapshot.roads
            val reopened = store.resume()!!
            assertTrue(session.saved && before != after && after == reopened.game.map().roads)
            assertEquals(money - draft.cost, session.status!!.budget)
            session.undo()
            session.settle()
            assertTrue(session.map!!.snapshot.roads == before && session.status!!.budget == money)
            session.redo()
            session.settle()
            assertTrue(session.map!!.snapshot.roads == after && session.status!!.budget == money - draft.cost)
        }

        // Open the empty tiles east of River crossing, keeping its budget.
        session.load(Source.AllTools("All tools", freeBuild = false))
        session.settle()
        session.street()
        tap(470.0, 680.0)
        tap(750.0, 680.0)
        session.settle()
        val baseline = session.map!!.snapshot.roads
        session.editRoads(RoadEditMode.PARALLEL, spacing = 80)
        tap(1000.0, 1000.0)
        session.settle()
        assertTrue(!session.canBuildLayout && session.layoutPreview!!.note.isNotEmpty())
        val stroke = Stroke(Point(590.0, 685.0), 2.0)
        session.touch(stroke, ended = false)
        session.settle()
        assertTrue(!session.canBuildLayout && session.layoutPreview!!.roads.first().points[1] == 760f)
        session.touch(stroke.moved(Point(590.0, 675.0)), ended = true)
        session.settle()
        assertTrue(session.canBuildLayout && session.layoutPreview!!.roads.first().points[1] == 600f)
        session.back()
        session.buildLayout()
        session.settle()
        assertNull(session.layoutPreview)
        assertEquals(baseline, session.map!!.snapshot.roads)
        tap(590.0, 675.0)
        session.settle()
        confirm()
        // The turn half of the Swift check builds turn lanes here, then
        // writes the town for the web game.
        assertNotEquals(baseline, session.map!!.snapshot.roads)
        assertFalse(session.canBuildLayout)
    }
}
