package com.playroadwright.game

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// Ports the plain street cases of ios/RoadEditCheck.swift. Upgrades,
// reshapes and the rest come with the road edit track.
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
        assertTrue(session.start != null && session.status!!.budget == money - 400)
        // The rest of the Swift check upgrades and reshapes this street.
        session.stopDrawing()
        session.undo()
        session.undo()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == original && !session.canUndo)
    }
}
