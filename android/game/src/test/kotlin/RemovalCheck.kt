package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/RemovalCheck.swift.
class RemovalCheck {
    @Test
    fun checkRoadRemoval() = checking {
        val store = store("Remove")
        val slot = store.add(river)
        val session = session(store)
        session.load(Source.Open(slot.id))
        session.settle()
        val left = Point(130.0, 400.0)
        val right = Point(370.0, 400.0)
        val middle = Point(250.0, 400.0)
        fun touch(point: Point, ended: Boolean = true) = session.touch(Stroke(point, 1.05), ended)

        session.street()
        touch(left)
        touch(right)
        session.settle()
        val bridge = session.map!!.snapshot.roads
        val before = session.status!!.budget
        session.removeRoads()
        touch(middle, ended = false)
        session.settle()
        assertTrue(session.removalPreview != null && session.removal == null)
        session.removeSelectedRoad()
        session.cancelTouch()
        session.settle()
        assertTrue(session.removalPreview == null && session.map!!.snapshot.roads == bridge)
        // The Swift check clears the start here, which cancels the touch.
        touch(middle)
        session.cancelTouch()
        session.settle()
        assertNull(session.removal)
        touch(middle)
        session.settle()
        assertTrue(session.removal != null && session.status!!.budget == before)
        touch(Point(250.0, 100.0))
        session.settle()
        assertNull(session.removal)
        touch(middle)
        session.settle()
        val selection = session.removal!!
        assertTrue(selection.refund > 0 && selection.line[0] == 130f && selection.line[1] == 400f)
        session.removeSelectedRoad()
        session.removeSelectedRoad()
        session.settle()
        val removed = session.map!!.snapshot.roads
        assertTrue(removed != bridge && session.status!!.budget == before + selection.refund)
        assertTrue(session.saved && session.removal == null && !session.canRedo)
        val saved = store.resume()!!
        assertEquals(removed, saved.game.map().roads)
        session.undo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == bridge && session.canRedo)
        touch(middle)
        session.settle()
        session.redo()
        session.settle()
        assertTrue(session.removal == null && !session.canRedo && session.map!!.snapshot.roads == removed)
        session.undo()
        session.settle()
        session.street()
        session.undo()
        session.settle()
        assertTrue(session.start == left && !session.canUndo)
        session.redo()
        session.settle()
        assertTrue(session.start == right && session.canRedo && session.map!!.snapshot.roads == bridge)
        session.undo()
        session.settle()
        touch(right)
        session.settle()
        assertTrue(!session.canRedo && session.canUndo && session.error == null)
        session.undo()
        session.settle()
        session.load(Source.Open(slot.id))
        session.settle()
        assertTrue(!session.canRedo && !session.canUndo && session.start == null)
    }

    // Not in the Swift check: Back clears the selection first, then
    // closes the bulldozer.
    @Test
    fun `Back clears the selection, then closes`() = checking {
        val store = store("Back")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        session.removeRoads()
        session.touch(Stroke(Point(130.0, 300.0), 1.05), ended = true)
        session.settle()
        assertNotNull(session.removal)
        assertTrue(session.back() && session.removal == null && session.tool is RoadRemovalTool)
        assertTrue(session.back() && session.tool == null)
    }
}
