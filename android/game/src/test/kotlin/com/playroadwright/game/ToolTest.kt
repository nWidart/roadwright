package com.playroadwright.game

import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.tools.Tool
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.StreetShape

// The tool seams: what the session asks of any tool, with a small tool
// that only records what it is told. Ported from no Swift check: iOS
// keeps every tool inside its session.
class ToolTest {
    private class Fake(val session: Session) : Tool {
        val replays = mutableListOf<Pair<Boolean, Any?>>()
        val taps = mutableListOf<Stroke>()
        override var draws = true
        override var stopsClock = true
        override var busy = false

        // One edit that Undo can take back.
        fun edit(note: Any?, change: (Game) -> Boolean) = session.enqueue { session.commit(note, by = this, change = change) }

        // One edit that Undo cannot take back, such as a bus stop.
        fun alter(change: (Game) -> Boolean) = session.enqueue { session.change(change) }

        override fun tap(stroke: Stroke) {
            taps += stroke
        }

        override fun touch(stroke: Stroke, ended: Boolean) {}
        override fun cancelTouch() {}
        override fun back() = false
        override val canGoBack = false
        override val hint: Hint? = null
        override fun replayed(redo: Boolean, note: Any?) {
            replays += redo to note
        }
    }

    // A short street west of the river, away from the bridge. It costs 100.
    private fun Game.buildWest(): Boolean {
        val plan = previewStreet(36f, 100f, 140f, 100f, 12f, StreetShape.Straight)
        return plan != null && plan.allowed && buildStreet(plan.id)
    }

    private suspend fun Checking.river(name: String): Session {
        val session = session(store(name))
        session.load(Source.Import(river))
        session.settle()
        return session
    }

    // Every edit gets its own note, even one with nothing to note, so Undo
    // never hands a tool the note of an edit that is still built.
    @Test
    fun `notes stay in line with the edits of Rust`() = checking {
        val session = river("Notes")
        val tool = Fake(session)
        session.open(tool)
        tool.edit("bridge") { it.buildBridge() }
        tool.edit(null) { it.buildWest() }
        session.settle()
        val built = session.status!!.budget
        assertEquals(listOf("bridge", null), session.notes)
        session.undo()
        session.settle()
        assertEquals(listOf<Pair<Boolean, Any?>>(false to null), tool.replays)
        assertEquals(2760, session.status?.budget)
        assertTrue(built < 2760)
        session.undo()
        session.settle()
        assertEquals(listOf<Pair<Boolean, Any?>>(false to null, false to "bridge"), tool.replays)
        assertEquals(3000, session.status?.budget)
        session.redo()
        session.settle()
        assertEquals(true to "bridge", tool.replays.last())
        // An edit that does not take changes nothing and notes nothing.
        tool.edit("refused") { false }
        session.waitForInput()
        assertEquals("The town changed. Try the edit again.", session.error)
        assertEquals(listOf<Any?>("bridge"), session.notes)
    }

    @Test
    fun `a tool that does not draw lets one finger move the map`() = checking {
        val session = river("Still")
        session.play(Playback.Speed.NORMAL)
        val tool = Fake(session).apply { draws = false; stopsClock = false }
        session.open(tool)
        assertTrue(!session.drawing && session.playing && session.tool === tool)
        // The iOS district planner stops the clock without drawing.
        tool.stopsClock = true
        session.toolChanged()
        assertTrue(!session.drawing && !session.playing)
        tool.draws = true
        session.toolChanged()
        assertTrue(session.drawing && !session.playing)
        // The player's choice to play comes back with the clock.
        tool.draws = false
        tool.stopsClock = false
        session.toolChanged()
        assertTrue(session.playing)
        session.stopDrawing()
        assertTrue(session.playing && session.tool == null)
    }

    @Test
    fun `a busy tool holds Undo and Redo`() = checking {
        val session = river("Busy")
        val tool = Fake(session)
        session.open(tool)
        tool.edit(null) { it.buildBridge() }
        session.settle()
        tool.busy = true
        assertFalse(session.canUndo)
        session.undo()
        session.settle()
        assertTrue(session.status?.budget == 2760 && tool.replays.isEmpty())
        tool.busy = false
        session.undo()
        session.settle()
        assertTrue(session.status?.budget == 3000 && tool.replays.size == 1)
    }

    @Test
    fun `the street tool reports what the player did`() = checking {
        val session = river("Cues")
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        fun tap(x: Double, y: Double) = session.touch(Stroke(Point(x, y), 1.05), ended = true)
        session.street()
        assertEquals(listOf(Cue.CHOOSE), cues)
        // The middle of the river is no place to start.
        tap(250.0, 400.0)
        tap(137.0, 400.0)
        tap(370.0, 400.0)
        session.settle()
        assertEquals(listOf(Cue.CHOOSE, Cue.REFUSED, Cue.ROAD_START, Cue.ROAD_BUILT), cues)
        session.undo()
        session.settle()
        assertEquals(Cue.UNDO, cues.last())
        // A drag that meets a road ticks once, not with every move.
        cues.clear()
        session.clearStart()
        val drag = Stroke(Point(137.0, 400.0), 1.05).moved(Point(300.0, 400.0))
        session.touch(drag, ended = false)
        session.settle()
        session.touch(drag.moved(Point(370.0, 400.0)), ended = false)
        session.settle()
        session.touch(drag.moved(Point(369.0, 400.0)), ended = false)
        session.settle()
        assertEquals(listOf(Cue.TICK), cues)
    }

    @Test
    fun `Redo puts the pin back at the end of the street`() = checking {
        val session = river("Redo")
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        session.settle()
        val end = session.start
        session.undo()
        session.settle()
        assertEquals(Point(130.0, 400.0), session.start)
        session.redo()
        session.settle()
        assertTrue(end != null && session.start == end)
    }

    // Another kind of tool hears that the town changed, but never gets a
    // note it cannot read.
    @Test
    fun `Undo gives a note only to the kind of tool that made it`() = checking {
        val session = river("Switch")
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        session.settle()
        val other = Fake(session)
        session.open(other)
        session.undo()
        session.settle()
        assertTrue(session.status?.budget == 3000)
        assertEquals(listOf<Pair<Boolean, Any?>>(false to null), other.replays)
        // A new street tool gets the note of a street.
        session.street()
        session.redo()
        session.settle()
        assertEquals(Point(370.0, 400.0), session.start)
    }

    // The tool names itself as the maker, so an edit that runs after the
    // player closed the tool still keeps its note for the next one.
    @Test
    fun `an edit that runs after its tool closed keeps its note`() = checking {
        val session = river("Closed")
        val tool = Fake(session)
        session.open(tool)
        tool.edit("bridge") { it.buildBridge() }
        session.stopDrawing()
        session.settle()
        val next = Fake(session)
        session.open(next)
        session.undo()
        session.settle()
        assertEquals(listOf<Pair<Boolean, Any?>>(false to "bridge"), next.replays)
    }

    @Test
    fun `a new town starts with no notes`() = checking {
        val session = river("Load")
        session.street()
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        session.settle()
        assertEquals(1, session.notes.size)
        session.load(Source.Import(river))
        session.settle()
        assertTrue(session.notes.isEmpty() && !session.canUndo && session.tool == null)
    }

    @Test
    fun `a preview that comes back after the tool closed is dropped`() = checking {
        val session = river("Late")
        session.street()
        val tool = session.tool as StreetTool
        session.touch(Stroke(Point(137.0, 400.0), 1.05), ended = true)
        session.settle()
        session.touch(Stroke(Point(137.0, 400.0), 1.05).moved(Point(300.0, 330.0)), ended = false)
        session.stopDrawing()
        session.settle()
        assertTrue(session.tool == null)
        assertNull(tool.preview)
        assertNull(tool.corner)
        assertFalse(session.drawing)
    }

    // A bus stop changes the town but not Rust's Undo history, so Redo
    // and Undo still bring back the street and hand over its note.
    @Test
    fun `an edit that Undo cannot take back leaves the notes alone`() = checking {
        val session = river("Outside")
        val tool = Fake(session)
        session.open(tool)
        tool.edit("A") { it.buildWest() }
        session.settle()
        session.undo()
        session.settle()
        tool.alter { true }
        session.settle()
        assertTrue(session.canRedo)
        session.redo()
        session.settle()
        assertEquals(true to "A", tool.replays.last())
        session.undo()
        session.settle()
        assertEquals(false to "A", tool.replays.last())
        // The status shows that an edit which leaves Redo standing made no
        // entry, whatever the tool said.
        tool.edit("stop") { true }
        session.settle()
        assertTrue(session.canRedo)
        assertTrue(session.notes.isEmpty())
        session.redo()
        session.settle()
        assertEquals(true to "A", tool.replays.last())
    }

    // The tool moves its pin and plays its sound before the town is saved.
    @Test
    fun `a tool finishes its edit before the save`() = checking {
        val session = river("Order")
        val tool = Fake(session)
        session.open(tool)
        var savedAtReturn: Boolean? = null
        session.enqueue {
            session.commit("A") { it.buildWest() }
            savedAtReturn = session.saved
        }
        session.settle()
        assertEquals(false, savedAtReturn)
        assertTrue(session.saved)
    }

    @Test
    fun `a tap on the map goes to a tool that does not draw`() = checking {
        val session = river("Tap")
        val tool = Fake(session)
        session.open(tool)
        val tap = Stroke(Point(137.0, 400.0), 1.05)
        session.tap(tap)
        assertTrue(tool.taps.isEmpty())
        tool.draws = false
        session.toolChanged()
        session.tap(tap)
        assertEquals(listOf(tap), tool.taps)
    }

    // As on iOS, the choose sound is for a tool that draws.
    @Test
    fun `only a tool that draws plays the choose sound`() = checking {
        val session = river("Choose")
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.open(Fake(session).apply { draws = false })
        assertTrue(cues.isEmpty())
        session.open(Fake(session))
        assertEquals(listOf(Cue.CHOOSE), cues)
    }
}
