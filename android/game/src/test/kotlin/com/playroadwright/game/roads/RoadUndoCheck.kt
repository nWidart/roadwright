package com.playroadwright.game.roads

import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.river
import com.playroadwright.game.session
import com.playroadwright.game.settle
import com.playroadwright.game.start
import kotlin.test.Test
import kotlin.test.assertEquals

// Not in the Swift checks, whose session keeps the pins whatever bar is
// open: Undo puts the pin back even when the street tool closed before
// Rust built the street.
class RoadUndoCheck {
    @Test
    fun `Undo puts the pin back after Done during a build`() = checking {
        val session = session(store("Done"))
        session.load(Source.Import(river))
        session.settle()
        val left = Point(130.0, 400.0)
        session.street()
        session.touch(Stroke(left, 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        // Done before the queue has built the street.
        session.stopDrawing()
        session.settle()
        session.street()
        session.undo()
        session.settle()
        assertEquals(left, session.start)
    }

    @Test
    fun `Undo puts the pin back after bulldozing during a build`() = checking {
        val session = session(store("Bulldoze"))
        session.load(Source.Import(river))
        session.settle()
        val left = Point(130.0, 400.0)
        session.street()
        session.touch(Stroke(left, 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        session.removeRoads()
        session.settle()
        session.street()
        session.undo()
        session.settle()
        assertEquals(left, session.start)
    }
}
