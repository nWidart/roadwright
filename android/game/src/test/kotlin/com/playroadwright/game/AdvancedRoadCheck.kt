package com.playroadwright.game

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.InspectedRoadAction
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.editRoad
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.advanced.openRoadGroup
import com.playroadwright.game.roads.advanced.reshapeRoad
import com.playroadwright.game.roads.advanced.roadEditMode
import com.playroadwright.game.roads.advanced.roadEdits
import com.playroadwright.game.roads.allTools
import com.playroadwright.game.roads.brush
import com.playroadwright.game.roads.clearEdits
import com.playroadwright.game.roads.clearTraffic
import com.playroadwright.game.roads.confirmRoad
import com.playroadwright.game.roads.grid
import com.playroadwright.game.roads.pendingRoad
import com.playroadwright.game.roads.removal
import com.playroadwright.game.roads.roadHint
import com.playroadwright.game.roads.roadPin
import com.playroadwright.game.roads.roadPlan
import com.playroadwright.game.roads.roadRefused
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.StreetShape

// Ports ios/AdvancedRoadCheck.swift: grids, the road card's edits, the
// brushes, lanes, bus lanes and the traffic brush.
class AdvancedRoadCheck {
    // Reshape opens with the road drawn last, even after Done, as the iOS
    // catalogue passes `session.road`. As on iOS, every way to draw sets
    // that road, the guide's first step too, and a load forgets it.
    @Test
    fun checkReshapeRoad() = checking {
        val store = store("Reshape")
        val session = session(store)
        allTools(session, store)
        val street = StreetTool.roads[0]
        val avenue = StreetTool.roads.first { it.name == "Avenue" }
        suspend fun draw(open: () -> Unit) {
            open()
            session.settle()
            session.stopDrawing()
            session.settle()
        }
        session.editRoads(RoadEditMode.DRAW, avenue)
        session.settle()
        assertEquals(avenue, session.reshapeRoad())
        session.stopDrawing()
        session.settle()
        assertEquals(avenue, session.reshapeRoad())
        draw { session.street() }
        assertEquals(street, session.reshapeRoad(), "The guide's street")
        draw { session.editRoads(RoadEditMode.DRAW, avenue) }
        allTools(session, store)
        assertEquals(street, session.reshapeRoad(), "Another town")
    }

    // A town that has not reached the road drawn last reshapes with the
    // Street.
    @Test
    fun checkReshapeRoadLevel() = checking {
        val session = session(store("Reshape level"))
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "Hamlet"))
        session.settle()
        val avenue = StreetTool.roads.first { it.name == "Avenue" }
        assertTrue(avenue.level > session.status!!.level)
        session.roadEdits.road = avenue
        assertEquals(StreetTool.roads[0], session.reshapeRoad())
    }

    @Test
    fun checkAdvancedRoads() = checking {
        // The Swift check runs in an all-tools copy of River crossing.
        val store = store("Advanced")
        val session = session(store)
        allTools(session, store)
        val inspection = Inspection(session)
        fun stroke(x: Double, y: Double) = Stroke(Point(x, y), 2.0)
        fun tap(x: Double, y: Double) = session.touch(stroke(x, y), ended = true)
        val before = session.map!!.snapshot.roads
        val money = session.status!!.budget
        session.editRoads(RoadEditMode.GRID, block = 64)
        tap(70.0, 680.0)
        tap(262.0, 680.0)
        tap(262.0, 560.0)
        session.settle()
        assertTrue(session.notice?.contains("water") == true && session.grid.axis != null)
        assertTrue(session.map!!.snapshot.roads == before && session.status!!.budget == money)
        session.clearEdits()
        tap(470.0, 680.0)
        tap(478.0, 681.0)
        session.settle()
        assertTrue(session.grid.axis == null && session.notice != null)
        tap(660.0, 685.0)
        session.settle()
        assertEquals(680.0, session.grid.axis?.y)
        val guide = session.grid.guide(64)
        assertTrue(guide.size == 4 && guide.last() == Point(662.0, 680.0))
        session.back()
        session.settle()
        assertTrue(session.grid.origin != null && session.grid.axis == null)
        tap(662.0, 680.0)
        session.touch(stroke(662.0, 560.0), ended = false)
        session.settle()
        val plan = session.roadPlan!!
        assertTrue(plan.allowed && plan.cost > 0 && plan.roads.size > 4, plan.note)
        session.cancelTouch()
        session.settle()
        assertTrue(session.grid.axis != null && session.map!!.snapshot.roads == before)
        tap(662.0, 560.0)
        session.settle()
        assertTrue(session.grid.origin == null && session.saved && session.status!!.budget == money - plan.cost)
        session.export(session.slots[0].id)
        session.settle()
        output(".grid.json").writeBytes(session.document!!)
        session.undo()
        session.settle()
        assertEquals(before, session.map!!.snapshot.roads)
        session.street()
        tap(470.0, 680.0)
        tap(750.0, 680.0)
        session.settle()
        val intact = session.map!!.snapshot.roads
        assertEquals(0, openRoadGroup(2, level = 1u))
        assertEquals(2, openRoadGroup(2, level = 5u))
        assertEquals(3, openRoadGroup(3, level = 1u))
        val oneWay = StreetTool.roads.first { it.name == "One-way street" }
        assertTrue(RoadEditMode.UPGRADE.confirmation == "Apply" && RoadEditMode.REMOVE_LANE.confirmation == "Remove")
        assertTrue(RoadEditMode.SMALL_BRUSH.confirmation == "Cut" && RoadEditMode.ADD_LANE.confirmation == "Build")
        for (action in listOf(
            InspectedRoadAction.AddLane, InspectedRoadAction.RemoveLane, InspectedRoadAction.Reshape,
            InspectedRoadAction.Upgrade(oneWay), InspectedRoadAction.Remove,
        )) {
            session.stopDrawing()
            inspection.inspect(InspectionRequest.Map(540f, 683f, 8f))
            session.settle()
            val picked = inspection.inspector.detail!!.frame.road!!
            assertTrue(picked.name == "Street" && picked.forward.toInt() == 1 && picked.backward.toInt() == 1)
            assertEquals(30u, picked.speed)
            inspection.editRoad(action)
            session.settle()
            assertTrue(inspection.inspector.detail == null && !session.playing)
            when (action) {
                InspectedRoadAction.AddLane, InspectedRoadAction.Reshape ->
                    assertTrue(session.roadPin?.pickX == 540f && session.roadPin?.pickY == 683f)
                is InspectedRoadAction.Upgrade ->
                    assertTrue(session.roadEditMode == RoadEditMode.UPGRADE && session.pendingRoad != null)
                InspectedRoadAction.RemoveLane ->
                    assertTrue(session.pendingRoad == null && session.roadHint.contains("at least one lane"))
                InspectedRoadAction.Remove -> assertEquals(picked.road, session.removal?.road)
            }
            if (action == InspectedRoadAction.AddLane) {
                assertEquals(1f, session.roadPin?.outward?.last())
                tap(650.0, 683.0)
                session.settle()
                assertTrue(session.pendingRoad != null && session.map!!.snapshot.roads == intact)
                session.confirmRoad()
                session.settle()
                assertTrue(session.saved && session.map!!.snapshot.roads != intact)
                session.stopDrawing()
                inspection.inspect(InspectionRequest.Map(590f, 685f, 8f))
                session.settle()
                inspection.editRoad(InspectedRoadAction.RemoveLane)
                session.settle()
                assertTrue(
                    session.roadEditMode == RoadEditMode.REMOVE_LANE && session.pendingRoad != null, session.roadHint)
                session.back()
                session.settle()
                assertTrue(session.pendingRoad == null)
                session.undo()
                session.settle()
            }
            session.stopDrawing()
            session.settle()
            assertTrue(session.tool == null && session.roadPin == null && session.pendingRoad == null)
            assertTrue(session.removal == null && session.map!!.snapshot.roads == intact)
        }
        for (mode in listOf(RoadEditMode.SMALL_BRUSH, RoadEditMode.LARGE_BRUSH)) {
            session.editRoads(mode)
            tap(600.0, 680.0)
            session.settle()
            assertTrue(session.pendingRoad != null && session.map!!.snapshot.roads == intact)
            session.cancelTouch()
            assertTrue(session.pendingRoad == null)
            tap(600.0, 680.0)
            session.settle()
            session.confirmRoad()
            session.settle()
            assertNotEquals(intact, session.map!!.snapshot.roads)
            session.undo()
            session.settle()
            assertEquals(intact, session.map!!.snapshot.roads)
        }
        session.editRoads(RoadEditMode.ADD_BUS)
        tap(540.0, 683.0)
        session.settle()
        assertTrue(session.roadPin != null && session.roadPlan == null)
        tap(650.0, 683.0)
        session.settle()
        assertTrue(session.pendingRoad != null && session.map!!.snapshot.roads == intact)
        session.confirmRoad()
        session.settle()
        assertTrue(session.roadPin == null && session.saved)
        val paint = session.map!!.snapshot.markings
        assertTrue(session.map!!.snapshot.paint.any { it.kind == 7 })
        session.export(session.slots[0].id)
        session.settle()
        output(".lane.json").writeBytes(session.document!!)
        session.editRoads(RoadEditMode.PAINT)
        session.touch(stroke(600.0, 685.0), ended = false)
        session.settle()
        assertTrue(session.roadPlan!!.allowed && session.roadPlan!!.cost < 0)
        tap(600.0, 685.0)
        session.settle()
        assertNotEquals(paint, session.map!!.snapshot.markings)
        session.undo()
        session.settle()
        assertEquals(paint, session.map!!.snapshot.markings)
        session.undo()
        session.settle()
        session.editRoads(RoadEditMode.ADD_LANE)
        val drag = stroke(540.0, 683.0).moved(Point(650.0, 683.0))
        session.touch(drag, ended = true)
        session.settle()
        assertTrue(session.pendingRoad != null && session.map!!.snapshot.roads == intact)
        session.confirmRoad()
        session.settle()
        assertTrue(session.saved && !session.canRedo && session.map!!.snapshot.paint.none { it.kind == 7 })
        val wide = session.map!!.snapshot.roads
        session.editRoads(RoadEditMode.REMOVE_LANE)
        tap(600.0, 677.0)
        session.settle()
        assertTrue(session.pendingRoad == null && session.roadRefused)
        tap(600.0, 685.0)
        session.settle()
        assertTrue(session.pendingRoad != null && session.map!!.snapshot.roads == wide)
        session.confirmRoad()
        session.settle()
        assertNotEquals(wide, session.map!!.snapshot.roads)
        session.undo()
        session.settle()
        assertEquals(wide, session.map!!.snapshot.roads)
        session.editRoads(RoadEditMode.CLEAR_TRAFFIC)
        tap(600.0, 680.0)
        session.settle()
        assertTrue(!session.brush.canClear && session.notice != null)
        session.street()
        session.undo()
        session.settle()
        assertTrue(session.start == null)
        session.undo()
        session.settle()
        assertTrue(session.start != null && session.status!!.budget == money && session.map!!.snapshot.roads == before)
        session.stopDrawing()
    }

    @Test
    fun checkTrafficBrush() = checking {
        val store = store("Traffic brush")
        val town = store.create(StartMap.Classic(ClassicMap.PEAK), "Traffic brush")
        for ((x, y, a, b) in listOf(listOf(215f, 480f, 285f, 480f), listOf(250f, 480f, 250f, 290f))) {
            val road = town.game.previewStreet(x, y, a, b, 6f, StreetShape.Straight)!!
            assertTrue(road.allowed && town.game.buildStreet(road.id))
        }
        val frame = town.game.advance(2100u)
        assertTrue(frame.vehicles > 0u)
        store.save(town)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        session.editRoads(RoadEditMode.CLEAR_TRAFFIC)
        val dab = Stroke(Point(frame.positions[0].toDouble(), frame.positions[1].toDouble()), 2.0)
        session.touch(dab, ended = false)
        session.settle()
        assertTrue(session.brush.vehicles.isNotEmpty() && !session.brush.canClear)
        session.touch(dab, ended = true)
        session.settle()
        assertTrue(session.brush.canClear && session.status!!.vehicles == frame.vehicles)
        session.back()
        session.clearTraffic()
        session.settle()
        assertTrue(!session.brush.canClear && session.status!!.vehicles == frame.vehicles)
        session.touch(dab, ended = true)
        session.settle()
        val selected = session.brush.vehicles.size / 2
        session.clearTraffic()
        session.settle()
        assertTrue(selected > 0 && session.status!!.vehicles == frame.vehicles - selected.toUInt())
        assertTrue(session.saved && !session.canUndo && session.map!!.snapshot.roads == town.game.map().roads)
        val reopened = store.resume()!!
        assertEquals(session.status!!.vehicles, reopened.game.advance(0u).vehicles)
        assertFalse(session.brush.canClear)
    }
}
