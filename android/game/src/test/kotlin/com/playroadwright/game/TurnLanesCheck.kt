package com.playroadwright.game

import com.playroadwright.game.inspection.point
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.junctions
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.group
import com.playroadwright.game.layouts.junctionPanel
import com.playroadwright.game.layouts.layoutCanBuild
import com.playroadwright.game.layouts.layoutDraft
import com.playroadwright.game.layouts.layoutSite
import com.playroadwright.game.layouts.previewJunction
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// Ports the turn half of ios/ParallelAndTurnCheck.swift: turn lanes
// across a road and on the side of it. The parallel half is
// ParallelAndTurnCheck, with the road edit track. The Swift check builds
// a parallel road first, which the turn lanes do not touch, and writes
// the town for the round trip once both halves have run.
class TurnLanesCheck {
    @Test
    fun checkTurnLanes() = checking {
        val store = store("Turns")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        fun tap(x: Double, y: Double) = session.touch(Stroke(Point(x, y), 2.0), ended = true)

        suspend fun confirm() {
            val before = session.map!!.snapshot.roads
            val money = session.status!!.budget
            val draft = session.layoutDraft!!
            assertTrue(session.layoutCanBuild && draft.cost > 0, draft.note)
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

        val turns = LayoutTool.choices.filter { it.group == 2 }
        assertEquals(2, turns.size)
        session.chooseLayout(turns[0])
        tap(560.0, 640.0)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft!!.note.contains("road"))
        tap(560.0, 681.0)
        session.settle()
        assertEquals(4, session.layoutDraft!!.lanes.size)
        confirm()
        session.chooseLayout(turns[1])
        session.touch(Stroke(Point(680.0, 676.0), 2.0).moved(Point(680.0, 684.0)), ended = true)
        session.settle()
        assertEquals(2, session.layoutDraft!!.lanes.size)
        confirm()
        // The junction panel's Layouts tab previews a layout on the junction
        // it shows, and builds nothing.
        session.junctions()
        tap(680.0, 680.0)
        session.settle()
        assertTrue(session.junctionPanel != null && session.layoutDraft == null)
        val original = session.map!!.snapshot.roads
        session.previewJunction(LayoutTool.choices[0])
        session.settle()
        val ring = session.layoutDraft!!.ring!!
        assertTrue(session.tool !is JunctionTool && ring.x == 680f && ring.y == 680f)
        assertEquals(original, session.map!!.snapshot.roads)
        session.junctions()
        tap(680.0, 680.0)
        session.settle()
        session.previewJunction(turns[0])
        session.settle()
        assertTrue(session.tool !is JunctionTool && session.layoutDraft != null)
        assertEquals(turns[0], (session.tool as LayoutTool).choice)
        assertEquals(Point(680.0, 680.0), session.layoutSite!!.point)
        assertEquals(original, session.map!!.snapshot.roads)
    }
}
