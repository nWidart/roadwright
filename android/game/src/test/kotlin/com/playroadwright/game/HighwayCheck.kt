package com.playroadwright.game

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.buildLayout
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.interchangeHint
import com.playroadwright.game.layouts.layoutCanBuild
import com.playroadwright.game.layouts.layoutDraft
import com.playroadwright.game.layouts.rotateInterchange
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.advanced.roadEditGroup
import com.playroadwright.game.roads.confirmRoad
import com.playroadwright.game.roads.highways.RampMode
import com.playroadwright.game.roads.highways.beginRamp
import com.playroadwright.game.roads.highways.buildRamp
import com.playroadwright.game.roads.highways.offersRamps
import com.playroadwright.game.roads.highways.rampCanBuild
import com.playroadwright.game.roads.highways.rampHint
import com.playroadwright.game.roads.highways.rampPreview
import com.playroadwright.game.roads.highways.rampProblem
import com.playroadwright.game.roads.highways.rampSite
import com.playroadwright.game.roads.options
import com.playroadwright.game.roads.pendingRoad
import com.playroadwright.game.roads.roadHint
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.roadPlan
import com.playroadwright.game.roads.street
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.InspectionRequest

// Ports ios/HighwayCheck.swift: interchanges on open ground and on a
// motorway, then exits and entrances. One part of the Swift check differs:
// it cancels a touch "while navigating" to keep the interchange's angle,
// then plainly to reset it. Here a second finger keeps the angle and
// Back resets it, as the iOS guide words it.
class HighwayCheck {
    @Test
    fun checkHighways() = checking {
        val store = store("Highways")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        val original = session.map!!.snapshot.roads
        val diamond = LayoutTool.choices[3]
        session.chooseLayout(diamond)
        assertFalse(session.drawing)
        session.chooseLayout(diamond, previewOnly = true)
        fun tap(x: Double, y: Double) = session.touch(Stroke(Point(x, y), 2.0), ended = true)
        tap(610.0, 200.0)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft?.roads?.isEmpty() == false)
        session.rotateInterchange(15)
        session.settle()
        assertTrue(session.layoutDraft?.note?.contains("locked") == true)
        session.buildLayout()
        session.stopDrawing()
        session.settle()
        assertEquals(original, session.map!!.snapshot.roads)
        session.load(Source.AllTools("Highways", freeBuild = true))
        session.settle()

        val motorway = StreetTool.roads.first { it.name == "Motorway" }
        session.chooseLayout(diamond)
        tap(475.0, 150.0)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft?.conflicts?.isEmpty() == false)
        assertTrue(session.layoutDraft?.note?.contains("water") == true)
        session.rotateInterchange(-5)
        session.settle()
        assertTrue(session.interchangeHint.contains("355°"), session.interchangeHint)
        tap(610.0, 200.0)
        session.settle()
        assertTrue(session.layoutCanBuild && session.layoutDraft?.note == "355°")
        session.touch(Stroke(Point(610.0, 200.0), 2.0).moved(Point(650.0, 200.0)), ended = true)
        session.settle()
        tap(570.0, 400.0)
        session.settle()
        assertTrue(!session.layoutCanBuild && session.layoutDraft?.note?.contains("2 m") == true)
        session.rotateInterchange(90)
        session.settle()
        assertTrue(session.layoutCanBuild && session.layoutDraft?.conflicts?.isEmpty() == true)
        // A second finger pans the map and keeps the angle.
        session.cancelTouch(navigating = true)
        tap(610.0, 200.0)
        session.settle()
        assertEquals("90°", session.layoutDraft?.note)
        // Back clears the preview and resets the angle.
        assertTrue(session.back())
        tap(610.0, 200.0)
        session.settle()
        assertEquals("0°", session.layoutDraft?.note)
        session.rotateInterchange(-15)
        session.settle()
        assertEquals("345°", session.layoutDraft?.note)
        assertTrue(session.layoutCanBuild && session.layoutDraft?.conflicts?.isEmpty() == true)
        session.street(motorway)
        tap(320.0, 200.0)
        tap(900.0, 200.0)
        session.settle()
        val through = session.map!!.snapshot.roads
        assertTrue(through != original)
        session.chooseLayout(diamond)
        tap(475.0, 150.0)
        session.settle()
        session.rotateInterchange(15)
        session.settle()
        tap(610.0, 200.0)
        session.settle()
        assertTrue(session.layoutCanBuild && session.layoutDraft?.note == "On highway", session.layoutDraft?.note)
        tap(475.0, 150.0)
        session.settle()
        assertTrue(session.interchangeHint.contains("15°"), session.interchangeHint)
        tap(610.0, 200.0)
        session.settle()
        session.buildLayout()
        session.settle()
        val connected = session.map!!.snapshot.roads
        assertTrue(connected != through && session.map!!.ends.any { it.x == 900f && it.y == 200f })
        session.load(Source.Resume)
        session.settle()
        assertEquals(connected, session.map!!.snapshot.roads)

        session.street(motorway)
        tap(320.0, 680.0)
        tap(900.0, 680.0)
        session.settle()
        session.back()
        session.street()
        session.settle()
        session.options = session.options.copy(level = 1)
        tap(520.0, 740.0)
        tap(700.0, 740.0)
        session.settle()
        for ((mode, pin, target) in listOf(Triple(RampMode.EXIT, 400.0, 520.0), Triple(RampMode.ENTRANCE, 820.0, 700.0))) {
            session.beginRamp(mode)
            // Streets shown and closed without a pick still reopens on Highways.
            session.roadMemory.group = 0
            assertEquals(2, session.roadEditGroup())
            tap(pin, 680.0)
            session.settle()
            tap(target, 740.0)
            session.settle()
            assertTrue(session.rampCanBuild && session.rampPreview?.toLevel == 1, session.rampHint)
            assertTrue(session.rampHint.contains("Connected · Level 1"), session.rampHint)
            session.stopDrawing()
            session.settle()
        }
        session.undo()
        session.settle()
        session.street()
        session.settle()
        session.options = session.options.copy(level = 0)
        tap(520.0, 740.0)
        tap(700.0, 740.0)
        session.settle()
        val localEnds = session.map!!.ends.filter { it.y == 740f }.map { it.x }.sorted()
        assertEquals(listOf(520f, 700f), localEnds, "Missing local road: ${session.notice}")
        val before = session.map!!.snapshot.roads
        val kerb = session.map!!.snapshot.rampKerbs.first { it.points[1] > 670 }
        assertTrue(session.offersRamps(kerb.road) && !session.offersRamps(UInt.MAX_VALUE))
        val pick = Point(400.0, 680.0)
        session.beginRamp(RampMode.EXIT, road = UInt.MAX_VALUE, point = pick)
        session.settle()
        assertTrue(session.rampSite == null && !session.rampCanBuild && session.rampProblem != null)
        // With no highway attachment, the bar shows Close, and Back closes
        // the tool even while a refusal shows, as on iOS.
        assertTrue(session.tool?.canGoBack == false && session.back() && session.tool == null)
        val inspection = Inspection(session)
        inspection.inspect(InspectionRequest.Map(400f, 680f, 8f))
        session.settle()
        val selected = inspection.inspector.detail!!.frame.road!!
        assertEquals(kerb.road, selected.road)
        inspection.beginRamp(RampMode.EXIT, selected.road, inspection.inspector.pickedPoint)
        session.settle()
        assertTrue(session.rampSite != null && session.rampPreview?.flipped == false)
        assertTrue(inspection.inspector.detail == null && session.rampCanBuild, session.rampHint)
        // A lane edit cannot confirm a ramp left in the inspector.
        session.editRoads(RoadEditMode.REMOVE_LANE)
        session.buildRamp()
        session.settle()
        assertTrue(session.rampSite == null && session.pendingRoad == null && session.rampPreview == null)
        assertEquals(before, session.map!!.snapshot.roads)
        // The ramp's extra lane is a lane Remove lane can take away.
        tap(400.0, 680.0)
        session.settle()
        assertTrue(session.pendingRoad != null && session.roadPlan?.roads?.size == 1, session.roadHint)
        session.confirmRoad()
        session.settle()
        assertNotEquals(before, session.map!!.snapshot.roads)
        session.undo()
        session.settle()
        assertEquals(before, session.map!!.snapshot.roads)
        session.beginRamp(RampMode.EXIT, road = selected.road, point = pick)
        session.settle()
        tap(520.0, 620.0)
        session.settle()
        assertTrue(session.rampProblem?.contains("right") == true, session.rampHint)
        tap(405.0, 690.0)
        session.settle()
        assertTrue(session.rampProblem?.contains("Too short") == true, session.rampHint)
        tap(370.0, 755.0)
        session.settle()
        assertTrue(!session.rampCanBuild && session.rampProblem?.contains("60°") == true, session.rampHint)
        session.buildRamp()
        session.settle()
        assertEquals(before, session.map!!.snapshot.roads)
        tap(520.0, 740.0)
        session.settle()
        assertTrue(session.rampCanBuild && session.rampPreview?.snapped == true, session.rampHint)
        assertEquals(1, session.rampPreview!!.slips.size)
        session.buildRamp()
        session.buildRamp()
        session.settle()
        val exit = session.map!!.snapshot.roads
        assertTrue(exit != before && session.saved)
        session.beginRamp(RampMode.ENTRANCE)
        tap(820.0, 680.0)
        session.settle()
        tap(700.0, 740.0)
        session.settle()
        assertTrue(session.rampCanBuild && session.rampPreview?.snapped == true, session.rampHint)
        val entrance = session.rampPreview!!
        assertTrue(entrance.flipped && entrance.slips.size == 1)
        assertTrue(entrance.line.first() < entrance.line[entrance.line.size - 2])
        session.buildRamp()
        session.settle()
        val loop = session.map!!.snapshot.roads
        assertTrue(loop != exit && session.map!!.ends.all { it.y != 740f })
        session.undo()
        session.settle()
        assertEquals(exit, session.map!!.snapshot.roads)
        session.redo()
        session.settle()
        session.load(Source.Resume)
        session.settle()
        assertTrue(session.map!!.snapshot.roads == loop && session.saved)
    }
}
