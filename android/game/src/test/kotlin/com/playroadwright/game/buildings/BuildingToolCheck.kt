package com.playroadwright.game.buildings

import com.playroadwright.game.Source
import com.playroadwright.game.buildBridge
import com.playroadwright.game.checking
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.river
import com.playroadwright.game.session
import com.playroadwright.game.settle
import com.playroadwright.game.towns.TownStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

// The building tool beyond what the Swift check reads from its session.
class BuildingToolCheck {
    // Before a removal the bar asks, and says that removing costs nothing.
    @Test
    fun `the removal question says it is free`() = checking {
        val session = session(store("Question"))
        session.load(Source.Import(river))
        session.settle()
        val home = session.map!!.lots.first { it.plot.model == 0u }.plot
        session.buildings(BuildingTool.Mode.Remove)
        session.touch(Stroke(Point(home.x.toDouble(), home.y.toDouble()), 1.0), ended = true)
        session.settle()
        val tool = session.tool as BuildingTool
        assertNotNull(tool.selection)
        assertEquals("Remove small residential? Free. Residents will leave town.", tool.hint.text)
    }

    // River crossing starts with no cards. Removing a home gives its card
    // back, and Undo and Redo take it away and bring it back again.
    @Test
    fun `the bar counts the cards after each edit`() = checking {
        val session = session(store("Deck"))
        session.load(Source.Import(river))
        session.settle()
        val home = session.map!!.lots.first { it.plot.model == 0u }.plot
        val at = Point(home.x.toDouble(), home.y.toDouble())
        fun tap(point: Point) = session.touch(Stroke(point, 1.0), ended = true)
        session.buildings(BuildingTool.Mode.Remove)
        session.settle()
        val tool = session.tool as BuildingTool
        assertEquals(0u, session.deck.choices[0].remaining)
        tap(at)
        session.settle()
        assertNotNull(tool.selection)
        tool.removeSelected()
        session.settle()
        assertEquals(1u, session.deck.choices[0].remaining)
        session.undo()
        session.settle()
        assertEquals(0u, session.deck.choices[0].remaining)
        session.redo()
        session.settle()
        assertEquals(1u, session.deck.choices[0].remaining)
        session.buildings(BuildingTool.Mode.Place(0u))
        assertEquals("Small home ×1", tool.name)
        tap(at)
        session.settle()
        assertEquals("Small home ×0", tool.name)
        assertEquals("None left · Choose another building", tool.hint.text)
    }

    // The town keeps one deck, read on a load and after every edit, Undo
    // and Redo, whichever tool made it. The building tool and the town's
    // progress both read it.
    @Test
    fun `the town keeps one deck`() = checking {
        val session = session(store("One deck"))
        val progress = Progress(session, Inspection(session))
        session.load(Source.Import(river))
        session.settle()
        assertEquals(0u, session.deck.choices[0].remaining)
        assertTrue(progress.missions)
        val home = session.map!!.lots.first { it.plot.model == 0u }.plot
        session.buildings(BuildingTool.Mode.Remove)
        session.touch(Stroke(Point(home.x.toDouble(), home.y.toDouble()), 1.0), ended = true)
        session.settle()
        (session.tool as BuildingTool).removeSelected()
        session.stopDrawing()
        session.settle()
        assertEquals(1u, session.deck.choices[0].remaining)
        session.undo()
        session.settle()
        assertEquals(0u, session.deck.choices[0].remaining)
        session.buildings(BuildingTool.Mode.Place(0u))
        assertEquals("Small home ×0", (session.tool as BuildingTool).name)
    }

    // The first Back drops the building picked to move. The second closes
    // the tool.
    @Test
    fun `a second Back closes the tool`() = checking {
        val session = session(store("Back"))
        session.load(Source.Import(river))
        session.settle()
        val home = session.map!!.lots.first().plot
        session.buildings(BuildingTool.Mode.Move)
        session.touch(Stroke(Point(home.x.toDouble(), home.y.toDouble()), 1.0), ended = true)
        session.settle()
        val tool = session.tool as BuildingTool
        assertNotNull(tool.selection)
        assertTrue(session.back())
        assertSame(tool, session.tool)
        assertNull(tool.selection)
        assertTrue(session.back())
        assertNull(session.tool)
    }

    // Lifting the finger where Rust refuses the building shows why in
    // the bar. It is no error, and the clock is not stopped for it.
    @Test
    fun `a refused site shows a notice`() = checking {
        val session = session(store("Refused"))
        session.load(Source.Import(river))
        session.settle()
        session.copyWithUnlimitedBuildings()
        session.settle()
        session.playing = true
        val count = session.map!!.lots.size
        session.touch(Stroke(Point(250.0, 400.0), 1.0), ended = true)
        session.settle()
        assertEquals("Put it beside a road.", session.notice)
        assertEquals(count, session.map!!.lots.size)
        // The tool holds the clock. Closed, it lets the town play again.
        session.stopDrawing()
        assertTrue(session.playing)
    }

    // An edit that was queued before the copy changes the town, then the
    // copy fails to save. No building tool opens on the original town.
    @Test
    fun `a copy that fails opens no tool`() = checking {
        val folder = root.resolve("Full")
        val session = session(TownStore(folder))
        session.load(Source.Import(river))
        session.settle()
        val original = session.slots.first().id
        session.enqueue { session.commit { it.buildBridge() } }
        folder.setWritable(false)
        try {
            session.copyWithUnlimitedBuildings()
            session.waitForInput()
        } finally {
            folder.setWritable(true)
        }
        assertNotNull(session.error)
        assertEquals(original, session.slots.first().id)
        assertNull(session.tool)
    }
}
