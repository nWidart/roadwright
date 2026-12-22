package com.playroadwright.game

import com.playroadwright.game.junctions.JunctionControl
import com.playroadwright.game.layouts.LayoutSite
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.ROAD_LAYOUTS_TAB
import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.group
import com.playroadwright.game.layouts.hint
import com.playroadwright.game.layouts.layoutCanBuild
import com.playroadwright.game.layouts.layoutDraft
import com.playroadwright.game.layouts.layoutSite
import com.playroadwright.game.layouts.rotateInterchange
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.openRoadGroup
import com.playroadwright.game.roads.advanced.roadEditGroup
import com.playroadwright.game.roads.removal
import com.playroadwright.game.roads.removeRoads
import com.playroadwright.game.roads.removeSelectedRoad
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.street
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/LayoutCheck.swift. Where the Swift check opens Upgrade and
// Reshape, which come with the road edit track, the street tool and its
// pin take their place: a layout keeps nothing of the road tool before it.
class LayoutCheck {
    @Test
    fun checkLayouts() = checking {
        val store = store("Layouts")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        val before = session.map!!.snapshot.roads
        val budget = session.status!!.budget
        val choices = LayoutTool.choices
        assertTrue(choices.first { it.turn == 1u }.hint.contains("on the road"))
        assertEquals(ROAD_LAYOUTS_TAB, openRoadGroup(ROAD_LAYOUTS_TAB, 1u))
        val dry = Stroke(Point(130.0, 230.0), 1.0)
        val wet = Stroke(Point(250.0, 400.0), 1.0)
        session.chooseLayout(choices[3])
        assertFalse(session.drawing)
        session.street()
        session.touch(dry, ended = true)
        session.chooseLayout(choices[0])
        // Streets shown and closed without a pick still reopens on Layouts.
        session.roadMemory.group = 0
        assertEquals(ROAD_LAYOUTS_TAB, session.roadEditGroup())
        session.touch(wet, ended = true)
        session.settle()
        assertTrue(session.start == null && session.layoutDraft?.allowed == false)
        session.buildLayout()
        session.touch(dry, ended = false)
        session.settle()
        assertTrue(session.layoutDraft?.allowed == true && !session.layoutCanBuild)
        session.buildLayout()
        session.cancelTouch()
        session.settle()
        assertTrue(session.layoutDraft == null && session.map!!.snapshot.roads == before)
        session.touch(dry, ended = true)
        session.settle()
        assertTrue(session.layoutCanBuild && session.status!!.budget == budget)
        val cost = session.layoutDraft!!.cost
        session.buildLayout()
        session.buildLayout()
        session.settle()
        assertTrue(session.saved && session.status!!.budget == budget - cost)
        val edited = session.map!!.snapshot.roads
        val reopened = store.resume()!!
        assertTrue(edited != before && reopened.game.map().roads == edited)
        session.touch(dry, ended = true)
        session.undo()
        session.settle()
        assertTrue(session.layoutDraft == null && session.status!!.budget == budget)
        assertTrue(session.map!!.snapshot.roads == before && !session.canUndo)
        session.redo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == edited && session.status!!.budget == budget - cost)
        session.undo()
        session.settle()
        // Changing tools discards an unconfirmed build or removal.
        session.touch(dry, ended = true)
        session.settle()
        assertTrue(session.layoutCanBuild)
        session.removeRoads()
        session.buildLayout()
        session.touch(Stroke(Point(130.0, 400.0), 1.0), ended = true)
        session.settle()
        assertTrue(session.layoutDraft == null && session.removal != null)
        session.chooseLayout(choices[0])
        session.removeSelectedRoad()
        session.settle()
        assertTrue(session.removal == null && session.map!!.snapshot.roads == before && session.canRedo)
        session.load(Source.AllTools("All tools", freeBuild = false))
        session.settle()
        // A layout must never keep the pin of the road tool before it.
        session.street(StreetTool.roads[1])
        session.touch(Stroke(Point(130.0, 400.0), 1.0), ended = true)
        session.settle()
        assertTrue(session.start != null)
        session.chooseLayout(choices[0])
        session.touch(dry, ended = true)
        session.settle()
        assertTrue(session.start == null && session.layoutCanBuild)
        session.chooseLayout(choices[4])
        session.settle()
        assertTrue(session.layoutDraft == null && session.map!!.snapshot.roads == before)
        val hillside = Stroke(Point(600.0, -400.0), 1.0).moved(Point(700.0, -338.0))
        session.touch(hillside, ended = true)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft!!.note.contains("water"))

        // The unlocked copy keeps its original budget. On clear land a
        // diamond fits, but the four loops of a cloverleaf cost too much.
        val turn = Stroke(Point(600.0, 350.0), 1.0).moved(Point(700.0, 412.0))
        assertEquals(turn.point, LayoutSite(choices[0], turn).point)
        session.touch(turn, ended = true)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft!!.cost > budget)
        session.chooseLayout(choices[3])
        session.touch(Stroke(turn.origin, 1.0), ended = true)
        session.settle()
        assertEquals(0, session.layoutSite?.degrees)
        session.touch(turn, ended = true)
        session.touch(Stroke(Point(610.0, 350.0), 1.0), ended = true)
        session.settle()
        assertEquals(32, session.layoutSite?.degrees)
        session.rotateInterchange(-1)
        session.settle()
        session.touch(Stroke(turn.origin, 1.0), ended = true)
        session.settle()
        val diamond = session.layoutDraft!!
        assertTrue(session.layoutCanBuild && diamond.note == "31°" && diamond.roads.isNotEmpty())
        session.buildLayout()
        session.settle()
        val placed = session.map!!.snapshot.roads
        assertTrue(placed != before && session.status!!.budget == budget - diamond.cost)
        session.load(Source.Resume)
        session.settle()
        assertTrue(session.map!!.snapshot.roads == placed && !session.canUndo)
        session.chooseLayout(choices[6])
        session.touch(turn, ended = true)
        session.stopDrawing()
        session.settle()
        assertTrue(session.layoutDraft == null && !session.drawing)
        assertNull(session.tool)
    }

    // Ports checkDivergingDiamond in ios/LayoutCheck.swift. The diverging
    // diamond comes after the other interchanges, with the turn lanes still
    // last. On dry land it builds with lights and dashed guides at its two
    // crossovers, and one Undo takes it all back.
    @Test
    fun checkDivergingDiamond() = checking {
        val session = freeBuild("Diverging", "Diverging diamond")
        val ddi = LayoutTool.choices.last { it.group == 1 }
        assertEquals("Diverging diamond", ddi.name)
        assertEquals(5u, ddi.level)
        assertEquals(listOf(0u, 1u), LayoutTool.choices.filter { it.index > ddi.index }.map { it.turn })
        val before = session.map!!.snapshot.roads
        val lamps = { session.status!!.lamps.size / JunctionControl.STRIDE }
        // The guides through a crossover are short dashed lines of kind 0,
        // as every centre line is, so only short ones beside a light count.
        val guides = {
            val lights = session.status!!.lamps
            val spots = (lights.indices step JunctionControl.STRIDE).map { JunctionControl(lights, it).point }
            session.map!!.snapshot.paint.count { mark ->
                mark.kind == 0 && maxOf(mark.bounds.width, mark.bounds.height) < 50 &&
                    spots.any { mark.bounds.inset(-10.0, -10.0).contains(it) }
            }
        }
        val paint = guides()
        val lit = lamps()

        session.chooseLayout(ddi)
        session.touch(Stroke(Point(-300.0, 350.0), 1.0).moved(Point(-200.0, 350.0)), ended = true)
        session.settle()
        val preview = session.layoutDraft!!
        assertTrue(session.layoutCanBuild && preview.note == "0°" && preview.roads.isNotEmpty(), preview.note)
        session.buildLayout()
        session.settle()
        assertTrue(session.map!!.snapshot.roads != before)
        // Two crossovers, each with a light on both of its ways in.
        assertTrue(lamps() >= lit + 4, "${lamps()} lamps, $lit before")
        assertTrue(guides() > paint, "${guides()} guides, $paint before")
        session.undo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == before && lamps() == lit && guides() == paint)
    }

    // A second finger keeps the angle of an interchange, as on iOS. A
    // finger that lifts over a bar resets it, as Back does.
    @Test
    fun checkInterchangeAngleOnCancel() = checking {
        val session = freeBuild("Angle", "Angle")
        val diamond = LayoutTool.choices.first { it.group == 1 }
        val turn = Stroke(Point(600.0, 350.0), 1.0).moved(Point(700.0, 407.7))
        val tap = Stroke(turn.origin, 1.0)
        session.chooseLayout(diamond)
        session.touch(turn, ended = true)
        session.settle()
        assertEquals(30, session.layoutSite?.degrees)
        // A second finger lands while the next stroke is still down.
        session.touch(tap, ended = false)
        session.cancelTouch(navigating = true)
        session.touch(tap, ended = true)
        session.settle()
        assertEquals(30, session.layoutSite?.degrees)
        // The next stroke lifts over the bar, then a new tap lands.
        session.touch(tap, ended = false)
        session.cancelTouch(navigating = false)
        session.touch(tap, ended = true)
        session.settle()
        assertEquals(0, session.layoutSite?.degrees)
    }

    // River crossing as an all-tools copy named `title` with free build,
    // kept in a store named `name`.
    private suspend fun Checking.freeBuild(name: String, title: String): Session {
        val store = store(name)
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        session.load(Source.AllTools(title, freeBuild = true))
        session.settle()
        return session
    }
}
