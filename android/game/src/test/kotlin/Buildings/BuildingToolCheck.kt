package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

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
