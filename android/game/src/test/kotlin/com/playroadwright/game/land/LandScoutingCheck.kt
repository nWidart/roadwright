package com.playroadwright.game.land

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.grown
import com.playroadwright.game.river
import com.playroadwright.game.settle
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Scouting, buying, swapping and borrowing land in a made-up town, with
// its last token in hand and a copper mine that has no site yet.
class LandScoutingCheck {
    private val far = LandTile(-1, 1)
    private val mine = LandTile(-1, -1)

    private suspend fun Checking.town(name: String = "last-token"): Session {
        val session = session(store("towns"))
        session.load(Source.Import(grown(name)))
        session.settle()
        session.land.open()
        session.settle()
        return session
    }

    private suspend fun Session.scout(tile: LandTile) {
        land.select(tile)
        settle()
        assertEquals(tile, land.scout?.tile)
    }

    private val Session.owned: Set<LandTile> get() = LandTile.tiles(map!!.snapshot.unlocked)

    @Test
    fun `a tile shows its land, and a second tap closes its card`() = checking {
        val session = town()
        val land = session.land
        assertEquals(true, land.scouts)
        assertNull(land.scout)
        session.scout(far)
        assertEquals("Tile (-1, 1)", land.scout!!.title)
        assertEquals(mine, land.scout!!.warning!!.let { LandTile(it.x, it.y) })
        land.select(far)
        session.settle()
        assertNull(land.scout)
        // A tile that is not next to the town has no card.
        land.select(LandTile(2, 2))
        session.settle()
        assertNull(land.scout)
        assertEquals(1, session.map!!.tileTokens)
    }

    @Test
    fun `a warned purchase leads to an advance that shows its site`() = checking {
        val session = town()
        val land = session.land
        session.scout(far)
        land.buy()
        assertTrue(land.busy)
        session.settle()
        assertTrue(!land.busy && far in session.owned && session.saved)
        assertEquals(far, land.opened?.tile)
        assertFalse(land.opened!!.swapped)
        val relief = land.scout!!.relief!!
        assertEquals(mine, land.scout!!.tile)
        assertFalse(session.canUndo && session.notes.isEmpty())
        // The card of another tile leaves the way out open.
        session.scout(LandTile(1, 1))
        assertNull(land.scout!!.relief)
        session.scout(mine)
        assertEquals(relief, land.scout!!.relief)
        land.advance()
        session.settle()
        assertTrue(mine in session.owned && land.scout == null)
        assertEquals(relief.site, land.site)
        assertEquals(relief.site.x.toDouble(), session.camera?.x)
        // Opened again, the land view offers the site instead of the mark.
        land.close()
        land.open()
        session.settle()
        assertNull(land.site)
        assertEquals(relief.site, land.guide)
        session.scout(LandTile(1, 1))
        assertEquals("0 tokens available · 1 token owed", land.scout!!.balance)
    }

    @Test
    fun `an exchange is an edit that Undo and Redo know`() = checking {
        val session = town()
        val land = session.land
        session.scout(far)
        land.buy()
        session.settle()
        val before = session.owned
        val swap = land.scout!!.swaps.first { it.x == far.x && it.y == far.y }
        val site = land.scout!!.relief!!.site
        land.exchange(swap)
        session.settle()
        assertTrue(mine in session.owned && far !in session.owned)
        assertTrue(session.canUndo && land.opened!!.swapped && land.opened!!.tile == mine)
        assertEquals(site, land.site)
        session.undo()
        session.settle()
        assertEquals(before, session.owned)
        assertTrue(land.opened == null && land.site == null)
        session.redo()
        session.settle()
        assertTrue(mine in session.owned && session.error == null)
    }

    // Buying land beyond the swapped tile cannot be undone, and then the
    // swap cannot either. The player reads why.
    @Test
    fun `a refused undo says why`() = checking {
        val session = town("level-4")
        val land = session.land
        // The town owns the middle tile and an empty one below it.
        val spare = LandTile(0, 1)
        val taken = LandTile(0, -1)
        session.scout(taken)
        land.exchange(land.scout!!.swaps.first { it.x == spare.x && it.y == spare.y })
        session.settle()
        session.scout(LandTile(0, -2))
        land.buy()
        session.settle()
        assertTrue(session.canUndo)
        val owned = session.owned
        session.undo()
        session.waitForInput()
        assertEquals("The tile is in use or would cut off another tile.", session.error)
        assertEquals(owned, session.owned)
        session.error = null
    }

    @Test
    fun `a card that Rust refuses says why and reads the town again`() = checking {
        val session = town()
        val land = session.land
        session.scout(far)
        // The town changes with the purchase already in the queue.
        val revision = land.scout!!.revision
        session.enqueue { session.commit { it.setAreas("[]", revision).isEmpty() } }
        land.buy()
        session.settle()
        assertEquals("The town changed. Scout the tile again.", land.refusal)
        assertTrue(land.scout!!.tile == far && land.scout!!.revision > revision)
        assertNull(land.opened)
        assertFalse(far in session.owned)
        // The next try works, and clears the reason.
        land.buy()
        session.settle()
        assertTrue(far in session.owned && land.refusal.isEmpty())
    }

    @Test
    fun `an edit takes the mark off the map and another town starts afresh`() = checking {
        val session = town()
        val land = session.land
        session.scout(mine)
        land.locate(land.scout!!.sites.first())
        assertNotNull(land.site)
        land.close()
        session.enqueue { session.commit { it.setAreas("[]", session.map!!.snapshot.revision).isEmpty() } }
        session.settle()
        assertTrue(land.site == null && land.scout == null)
        session.load(Source.Import(river))
        session.settle()
        assertNull(land.scouts)
        land.open()
        session.settle()
        assertEquals(false, land.scouts)
        land.select(LandTile(1, 0))
        session.settle()
        assertNull(land.scout)
    }
}
