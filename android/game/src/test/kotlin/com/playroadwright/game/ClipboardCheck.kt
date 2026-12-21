package com.playroadwright.game

import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.clipboard.ClipboardTool
import com.playroadwright.game.roads.clipboard.openClipboard
import com.playroadwright.game.roads.clipboard.summary
import com.playroadwright.game.tools.Hint
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.yield

// Ports ios/ClipboardCheck.swift. The Swift session holds the clipboard
// for good; here the tool holds what it shows while it is open, and
// `clipboard` reads it. The web game checks the two pastes in the round
// trip.
class ClipboardCheck {
    private val Session.clipboard: ClipboardTool get() = tool as ClipboardTool

    @Test
    fun checkClipboard() = checking {
        val store = store("Clipboard")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        session.load(Source.Unlimited)
        session.settle()
        val before = session.map!!.snapshot
        val money = session.status!!.budget
        val first = Stroke(Point(195.0, 590.0), 2.0)
        val last = Stroke(Point(10.0, 200.0), 1.0)
        val drag = first.moved(last.point)
        session.openClipboard()
        session.touch(first, ended = true)
        session.touch(last, ended = true)
        session.settle()
        assertTrue(session.clipboard.canTake && !session.canUndo)
        val selection = session.clipboard.preview!!
        assertTrue(selection.segments == 1u && selection.buildings == 5u)
        session.clipboard.filter(roads = false, buildings = true)
        session.settle()
        assertTrue(session.clipboard.preview!!.roads.isEmpty() && session.clipboard.preview!!.plots.size == 5)
        // The filter made a new preview, so the old one cuts nothing.
        session.clipboard.takeArea(cut = true, id = selection.id)
        session.settle()
        assertTrue(!session.canUndo && session.map!!.snapshot.buildings == before.buildings)
        session.clipboard.filter(roads = true, buildings = true)
        session.touch(drag, ended = false)
        session.settle()
        assertFalse(session.clipboard.canTake)
        session.cancelTouch()
        session.settle()
        assertTrue(session.clipboard.canTake)
        session.clipboard.takeArea(cut = false, id = session.clipboard.preview!!.id)
        session.settle()
        assertTrue(session.clipboard.pasting && !session.canUndo)
        session.touch(Stroke(Point(122.0, 400.0), 1.0), ended = true)
        session.settle()
        assertTrue(!session.clipboard.canPaste && session.clipboard.preview?.allowed == false)
        session.clipboard.pasteArea()
        session.settle()
        assertTrue(session.map!!.snapshot.roads == before.roads && !session.canUndo)
        session.back()
        assertTrue(session.clipboard.pasting && session.clipboard.preview == null)
        for (x in listOf(500.0, 600.0)) {
            session.touch(Stroke(Point(x, 400.0), 1.0), ended = true)
            session.settle()
            val cost = session.clipboard.preview!!.cost
            assertTrue(session.clipboard.canPaste && cost == 260, "cost $cost")
            val budget = session.status!!.budget
            session.touch(first, ended = false)
            session.cancelTouch()
            session.settle()
            assertTrue(session.clipboard.canPaste && session.clipboard.destination?.x == x)
            session.clipboard.pasteArea()
            session.clipboard.pasteArea()
            session.settle()
            assertTrue(session.status!!.budget == budget - cost && session.saved)
            assertTrue(session.clipboard.pasting && !session.clipboard.canPaste)
        }
        val edited = store.resume()!!
        output(".clipboard.json").writeBytes(edited.export())
        session.undo()
        session.settle()
        assertEquals(money - 260, session.status!!.budget)
        session.redo()
        session.settle()
        assertEquals(money - 520, session.status!!.budget)
        session.clipboard.newSelection()
        session.touch(drag, ended = true)
        session.settle()
        val cut = session.clipboard.preview!!
        session.clipboard.takeArea(cut = true, id = cut.id)
        session.settle()
        assertTrue(session.status!!.budget == money - 520 - cut.cost && cut.cost < 0)
        assertEquals(edited.game.map().buildings.size - 30, session.map!!.snapshot.buildings.size)
        session.undo()
        session.settle()
        assertEquals(money - 520, session.status!!.budget)
        assertEquals(edited.game.map().buildings.size, session.map!!.snapshot.buildings.size)
        session.stopDrawing()
        session.openClipboard()
        assertTrue(session.clipboard.hasCopy && !session.clipboard.pasting)
        session.clipboard.resumePaste()
        assertTrue(session.clipboard.pasting)
        session.touch(first, ended = false)
        session.load(Source.Resume)
        session.settle()
        // A new town has nothing on the clipboard.
        assertTrue(session.tool == null && !session.drawing)
        session.openClipboard()
        assertFalse(session.clipboard.hasCopy)
        assertNull(session.error)
    }

    // The line above the bar, as the iOS ClipboardHint words it. The
    // filters outlast the tool, as on the iOS session.
    @Test
    fun `the hint follows the selection`() = checking {
        val session = session(store("Hints"))
        session.load(Source.Import(river))
        session.settle()
        session.openClipboard()
        val tool = session.clipboard
        assertEquals(Hint("Drag or tap two corners · Pan and zoom with two fingers"), tool.hint)
        session.touch(Stroke(Point(195.0, 590.0), 2.0), ended = true)
        session.settle()
        assertTrue(tool.canGoBack)
        assertEquals("Tap the opposite corner", tool.hint.text)
        session.touch(Stroke(Point(10.0, 200.0), 1.0), ended = true)
        session.settle()
        val refund = -tool.preview!!.cost
        assertEquals("Cut refunds ${dollars(refund, signed = false)} · Copy keeps the original", tool.hint.text)
        assertEquals("1 segment · 5 buildings", tool.preview!!.summary)
        tool.filter(roads = false, buildings = false)
        assertEquals("Choose roads, buildings or both", tool.hint.text)
        session.stopDrawing()
        session.openClipboard()
        assertTrue(!session.clipboard.roads && !session.clipboard.buildings && !session.clipboard.canGoBack)
        session.clipboard.filter(roads = true, buildings = true)
        session.touch(Stroke(Point(195.0, 590.0), 2.0).moved(Point(10.0, 200.0)), ended = true)
        session.settle()
        session.clipboard.takeArea(cut = false, id = session.clipboard.preview!!.id)
        session.settle()
        assertEquals(Hint("1 segment · 5 buildings · Tap or drag to preview"), session.clipboard.hint)
        session.touch(Stroke(Point(122.0, 400.0), 1.0), ended = true)
        session.settle()
        assertTrue(session.clipboard.hint.refused)
        // Back drops the paste position, then closes the tool.
        assertTrue(session.back() && session.clipboard.pasting && session.tool != null)
        assertTrue(session.back() && session.tool == null)
    }

    // A copy of River crossing with no deck, its west bank copied, and the
    // paste aimed across the river, where it fits.
    private suspend fun Checking.pasting(): Session {
        val session = session(store("Pasting"))
        session.load(Source.Import(river))
        session.settle()
        session.load(Source.Unlimited)
        session.settle()
        session.openClipboard()
        session.touch(Stroke(Point(195.0, 590.0), 2.0).moved(Point(10.0, 200.0)), ended = true)
        session.settle()
        session.clipboard.takeArea(cut = false, id = session.clipboard.preview!!.id)
        session.settle()
        aim(session, 500.0)
        return session
    }

    private suspend fun aim(session: Session, x: Double) {
        session.touch(Stroke(Point(x, 400.0), 1.0), ended = true)
        session.settle()
        assertTrue(session.clipboard.canPaste)
    }

    // Undo calls cancelTouch first, which asks again for the paste at the
    // old destination. The undo must drop it, or Paste would confirm a
    // preview made on the town before the undo, at that town's price.
    @Test
    fun `undo drops the paste position`() = checking {
        val session = pasting()
        val tool = session.clipboard
        tool.pasteArea()
        session.settle()
        aim(session, 600.0)
        session.undo()
        session.settle()
        assertTrue(tool.destination == null && tool.preview == null && !tool.canPaste)
    }

    // While an edit waits in the queue the bar is off, as on iOS: Copy,
    // Cut, Paste, Back, Undo and Redo do nothing, and a second finger on
    // the map does not drop the edit.
    @Test
    fun `the bar waits for an edit`() = checking {
        val session = session(store("Busy"))
        session.load(Source.Import(river))
        session.settle()
        session.load(Source.Unlimited)
        session.settle()
        session.openClipboard()
        val tool = session.clipboard
        session.touch(Stroke(Point(195.0, 590.0), 2.0).moved(Point(10.0, 200.0)), ended = true)
        session.settle()
        tool.takeArea(cut = false, id = tool.preview!!.id)
        assertTrue(tool.busy && !tool.canTake)
        session.settle()
        aim(session, 500.0)
        tool.pasteArea()
        session.settle()
        aim(session, 600.0)
        val budget = session.status!!.budget
        tool.pasteArea()
        assertTrue(tool.busy && !tool.canPaste && !session.canUndo)
        assertTrue(session.back() && tool.destination != null)
        session.cancelTouch()
        session.settle()
        assertEquals(budget - 260, session.status!!.budget)
    }

    // A paste still in the queue when the tool closes never happens.
    @Test
    fun `closing the tool drops a queued paste`() = checking {
        val session = pasting()
        val budget = session.status!!.budget
        session.clipboard.pasteArea()
        session.stopDrawing()
        session.settle()
        assertEquals(budget, session.status!!.budget)
    }

    // A second finger lands while Rust works out the preview of a drag
    // that made no box. Its late answer must not show.
    @Test
    fun `a pinch drops the preview of the drag`() = checking {
        val session = session(store("Pinch"))
        session.load(Source.Import(river))
        session.settle()
        session.openClipboard()
        session.touch(Stroke(Point(195.0, 590.0), 2.0).moved(Point(10.0, 200.0)), ended = false)
        // Let the queue start asking Rust for the preview.
        yield()
        session.cancelTouch()
        session.settle()
        assertNull(session.clipboard.preview)
    }
}
