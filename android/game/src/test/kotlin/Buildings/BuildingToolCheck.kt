package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

// The building tool beyond what the Swift check reads from its session.
class BuildingToolCheck {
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
