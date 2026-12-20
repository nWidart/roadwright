package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// Ports the turn half of ios/ParallelAndTurnCheck.swift: turn lanes
// across a road and on the side of it. The parallel half is
// ParallelAndTurnCheck, with the road edit track. The Swift check builds
// a parallel road first, which the turn lanes do not touch, and writes
// the town for the round trip once both halves have run. It ends by
// previewing layouts from the junction panel, which comes with the
// junction track.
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
            val draft = session.layoutPreview!!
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
        assertTrue(!session.layoutCanBuild && session.layoutPreview!!.note.contains("road"))
        tap(560.0, 681.0)
        session.settle()
        assertEquals(4, session.layoutPreview!!.lanes.size)
        confirm()
        session.chooseLayout(turns[1])
        session.touch(Stroke(Point(680.0, 676.0), 2.0).moved(Point(680.0, 684.0)), ended = true)
        session.settle()
        assertEquals(2, session.layoutPreview!!.lanes.size)
        confirm()
    }
}
