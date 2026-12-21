package com.playroadwright.game

import com.playroadwright.game.buildings.selection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.RoadRemovalTool
import com.playroadwright.game.roads.removal
import com.playroadwright.game.roads.removalPreview
import com.playroadwright.game.roads.removeRoads
import com.playroadwright.game.roads.removeSelectedRoad
import com.playroadwright.game.roads.street
import com.playroadwright.game.roads.summary
import java.util.Locale
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.RoadRemoval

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

    // Not in the Swift check: a road can be within reach from the middle
    // of a home, and the bulldozer picks the home from there, as on iOS.
    @Test
    fun `A building under the finger is picked before the road`() = checking {
        val session = session(store("Home"))
        session.load(Source.Import(river))
        session.settle()
        // A point in a home with a road within reach.
        var home: Point? = null
        session.enqueue {
            home = session.map!!.lots.firstNotNullOfOrNull { lot ->
                (-12..12).flatMap { dx -> (-12..12).map { dy -> Point(lot.plot.x + dx * 1.0, lot.plot.y + dy * 1.0) } }
                    .firstOrNull { point ->
                        val (x, y) = point.x.toFloat() to point.y.toFloat()
                        val reach = Stroke(point, 1.05).reach
                        session.ask { it.buildingTarget(x, y) != null && it.roadRemoval(x, y, reach) != null } == true
                    }
            }
        }
        session.settle()
        session.removeRoads()
        session.touch(Stroke(home!!, 1.05), ended = true)
        session.settle()
        assertTrue(session.removal == null && session.selection != null && session.notice == null)
    }

    @Test
    fun `A missed tap reads as on iOS`() = checking {
        val session = session(store("Miss"))
        session.load(Source.Import(river))
        session.settle()
        session.removeRoads()
        session.touch(Stroke(Point(250.0, 100.0), 1.05), ended = true)
        session.settle()
        assertEquals("Tap a building or road", session.notice)
    }

    // Not in the Swift checks: the question names the refund, or says there
    // is none, warns about buildings left without a road, and says when a
    // ramp takes its auxiliary lane with it.
    @Test
    fun `The question names the refund and the buildings cut off`() {
        val line = listOf(0f, 0f, 0f, 1500f)
        fun question(refund: Int, lostAccess: UInt = 0u, auxiliaryLane: Boolean = false) = RoadRemoval(
            road = 1u, revision = 1u, line = line, width = 8f,
            refund = refund, lostAccess = lostAccess, auxiliaryLane = auxiliaryLane).summary
        // The money groups its digits by the language, as DollarsTest shows.
        val before = Locale.getDefault()
        Locale.setDefault(Locale.US)
        try {
            assertEquals("Remove 1500 m of road? · \$1,234 refund", question(1234))
            assertEquals("Remove 1500 m of road? · No refund", question(0))
            assertEquals("Remove 1500 m of road? · \$5 refund\n1 building will lose road access", question(5, 1u))
            assertEquals("Remove 1500 m of road? · No refund\n3 buildings will lose road access", question(0, 3u))
            assertEquals("Remove ramp and auxiliary lane? · \$96 refund", question(96, auxiliaryLane = true))
        } finally {
            Locale.setDefault(before)
        }
    }
}
