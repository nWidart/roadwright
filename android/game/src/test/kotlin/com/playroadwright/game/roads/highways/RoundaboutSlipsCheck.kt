package com.playroadwright.game.roads.highways

import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.junctions.junctions
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.junctionPanel
import com.playroadwright.game.layouts.layoutCanBuild
import com.playroadwright.game.layouts.layoutDraft
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.river
import com.playroadwright.game.roads.advanced.ROAD_TOOLS_TAB
import com.playroadwright.game.roads.advanced.roadEditGroup
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.street
import com.playroadwright.game.session
import com.playroadwright.game.settle
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// Roundabout slips, which no Swift check covers: a tap beside the ring
// builds nothing, a tap on its centre previews the slips, Build adds them
// and one Undo takes them back.
class RoundaboutSlipsCheck {
    @Test
    fun checkRoundaboutSlips() = checking {
        val store = store("Slips")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        // Open the empty tiles east of River crossing, keeping its budget.
        session.load(Source.AllTools("All tools", freeBuild = false))
        session.settle()
        fun tap(x: Double, y: Double) = session.touch(Stroke(Point(x, y), 2.0), ended = true)
        session.street()
        tap(470.0, 680.0)
        tap(750.0, 680.0)
        session.settle()
        session.back()
        tap(610.0, 600.0)
        tap(610.0, 760.0)
        session.settle()
        session.chooseLayout(LayoutTool.choices[0])
        tap(610.0, 680.0)
        session.settle()
        assertTrue(session.layoutCanBuild, session.layoutDraft?.note)
        session.buildLayout()
        session.settle()
        val ring = session.map!!.snapshot.roads
        val money = session.status!!.budget

        session.roundaboutSlips()
        var slips = session.tool as RoundaboutSlipsTool
        // Streets shown and closed without a pick still reopens on Tools.
        session.roadMemory.group = 0
        assertEquals(ROAD_TOOLS_TAB, session.roadEditGroup())
        assertEquals("Tap the centre of a four-way roundabout", slips.hint.text)
        tap(520.0, 600.0)
        session.settle()
        assertTrue(!slips.canBuild && slips.hint.refused)
        slips.build()
        session.settle()
        assertEquals(ring, session.map!!.snapshot.roads)
        // A refused tap selects nothing, so the bar shows Close, and Back
        // closes the tool, as on iOS.
        assertTrue(!slips.canGoBack && session.back() && session.tool == null)
        session.roundaboutSlips()
        slips = session.tool as RoundaboutSlipsTool
        tap(610.0, 680.0)
        session.settle()
        val plan = slips.plan!!
        assertTrue(slips.canBuild && plan.allowed && plan.roads.isNotEmpty(), plan.note)
        assertTrue(slips.back() && !slips.canBuild && slips.plan == null)
        tap(610.0, 680.0)
        session.settle()
        slips.build()
        slips.build()
        session.settle()
        assertTrue(session.map!!.snapshot.roads != ring && session.status!!.budget == money - plan.cost)
        assertTrue(session.saved && slips.plan == null && !slips.canBuild)
        session.undo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == ring && session.status!!.budget == money)
        // From the junction panel of a ring entry, the slips preview at once.
        session.junctions()
        tap(592.0, 680.0)
        session.settle()
        assertTrue(session.junctionPanel?.ring != null)
        session.previewSlips()
        session.settle()
        slips = session.tool as RoundaboutSlipsTool
        assertTrue(slips.canBuild && slips.plan == plan, slips.plan?.note)
        assertEquals(ring, session.map!!.snapshot.roads)
    }
}
