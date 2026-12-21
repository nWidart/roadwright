package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.advanced.roadEditMode
import com.playroadwright.game.roads.roadPin
import com.playroadwright.game.roads.roadPlan
import com.playroadwright.game.roads.street
import com.playroadwright.game.roads.summary
import com.playroadwright.game.towns.Town
import java.util.UUID
import kotlin.math.abs
import kotlin.math.cos
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

// Ports ios/RoadEditCheck.swift: streets, then upgrades and reshapes.
class RoadEditCheck {
    @Test
    fun checkRoadEdits() = checking {
        // The Swift check runs in an all-tools copy of River crossing.
        val store = store("Edits")
        val town = store.add(river)
        town.game.unlockTools()
        store.save(town)
        val session = session(store)
        session.load(Source.Open(town.id))
        session.settle()
        val original = session.map!!.snapshot.roads
        val money = session.status!!.budget
        val left = Point(70.0, 680.0)
        val middle = Point(250.0, 680.0)
        val right = Point(350.0, 680.0)
        fun tap(p: Point, zoom: Double = 1.0) = session.touch(Stroke(p, zoom), ended = true)
        session.street()
        tap(left)
        tap(right)
        session.settle()
        assertEquals(right, session.start)
        session.clearStart()
        tap(Point(150.0, 560.0))
        // A zoom change puts the street within the pin's tap radius. A drag
        // back to the pin still cancels, but a tap on the street must join it.
        tap(Point(150.0, 665.0), zoom = 2.0)
        session.settle()
        val near = session.start!!
        assertTrue(abs(near.y - 665) < 0.1)
        val cancel = Stroke(near, 0.8).moved(middle).moved(Point(150.0, 680.0))
        session.touch(cancel, ended = true)
        session.settle()
        assertTrue(session.start == near && session.status!!.budget == money - 385)
        session.touch(Stroke(Point(150.0, 680.0), 0.8), ended = false)
        session.settle()
        assertTrue(session.preview?.summary?.contains("Junction") == true)
        tap(Point(150.0, 680.0), zoom = 0.8)
        session.settle()
        assertTrue(session.map!!.snapshot.junctions.any { abs(it.x - 150) < 0.1 && it.y == 680f })
        session.undo()
        session.undo()
        session.settle()
        tap(Point(150.0, 680.0))
        session.settle()
        val bridge = session.map!!.snapshot.roads
        val balance = money - 400
        assertTrue(session.start != null && session.status!!.budget == balance)
        session.editRoads(RoadEditMode.UPGRADE, StreetTool.roads[1])
        session.touch(Stroke(middle, 1.0), ended = false)
        session.settle()
        assertTrue(session.start == null && session.roadEditMode == RoadEditMode.UPGRADE)
        val plan = session.roadPlan!!
        assertTrue(plan.allowed && plan.cost == 200 && plan.roads.size == 1)
        assertEquals(bridge, session.map!!.snapshot.roads)
        session.cancelTouch()
        session.settle()
        assertTrue(session.roadPlan == null && session.status!!.budget == balance)
        tap(middle)
        session.settle()
        assertTrue(session.saved && session.status!!.budget == balance - plan.cost)
        assertTrue(session.map!!.roads.any { it.width == StreetTool.roads[1].width })
        val upgraded = session.map!!.snapshot.roads
        session.undo()
        session.settle()
        assertTrue(session.canRedo && session.map!!.snapshot.roads == bridge)
        session.redo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == upgraded && session.status!!.budget == balance - plan.cost)
        tap(middle)
        session.settle()
        assertTrue(session.notice?.contains("Already") == true)
        session.undo()
        session.settle()
        assertTrue(session.start == null && session.map!!.snapshot.roads == bridge)

        session.editRoads(RoadEditMode.UPGRADE, StreetTool.roads[3])
        val swipe = Stroke(Point(320.0, 680.0), 1.0).moved(Point(170.0, 680.0))
        session.touch(swipe, ended = true)
        session.settle()
        assertTrue(session.map!!.directions.size == 1 && cos(session.map!!.directions[0].angle) < 0)
        session.undo()
        session.editRoads(RoadEditMode.RESHAPE)
        tap(Point(165.0, 680.0))
        session.settle()
        assertTrue(session.roadPin?.junction == true && abs(session.roadPin!!.x - 150) < 0.01)
        // The second contact is zoomed in. Keep the first contact's reach.
        session.touch(Stroke(Point(150.0, 690.0), 8.0), ended = false)
        session.settle()
        assertEquals(3, session.roadPlan?.roads?.size)
        session.cancelTouch()
        session.settle()
        assertTrue(session.roadPin != null && session.roadPlan == null)
        tap(Point(150.0, 560.0), zoom = 8.0)
        session.settle()
        assertTrue(session.notice != null && session.roadPin != null && session.map!!.snapshot.roads == bridge)
        tap(Point(150.0, 690.0), zoom = 8.0)
        session.settle()
        assertTrue(session.saved && session.map!!.snapshot.junctions.any { it.x == 150f && it.y == 690f })
        session.undo()
        session.settle()
        assertTrue(session.roadPin == null && session.map!!.snapshot.roads == bridge)

        val bend = Stroke(middle, 1.0).moved(Point(250.0, 640.0))
        session.touch(bend, ended = false)
        session.settle()
        val bent = session.roadPlan!!
        assertTrue(bent.allowed && bent.cost > 0 && bent.roads.size == 1)
        session.touch(bend, ended = true)
        session.settle()
        assertTrue(session.saved && session.status!!.budget == balance - bent.cost)
        session.export(session.slots[0].id)
        session.settle()
        val saved = Town.open(UUID.randomUUID(), session.document!!)
        assertEquals(session.map!!.snapshot.roads, saved.game.map().roads)
        assertNotEquals(bridge, session.map!!.snapshot.roads)
        session.undo()
        session.settle()
        tap(middle)
        session.street()
        session.settle()
        assertTrue(session.roadPin == null && session.start == null && session.roadEditMode == RoadEditMode.DRAW)
        session.editRoads(RoadEditMode.RESHAPE)
        session.undo()
        session.settle()
        assertTrue(session.start == null && session.canUndo)
        session.undo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == original && session.start == null && !session.canUndo)
        session.stopDrawing()
    }
}
