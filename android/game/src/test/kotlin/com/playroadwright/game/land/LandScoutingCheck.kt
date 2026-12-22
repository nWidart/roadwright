package com.playroadwright.game.land

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.grown
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.river
import com.playroadwright.game.settle
import com.playroadwright.game.towns.Camera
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
    // An empty tile that the town of level 4 owns.
    private val spare = LandTile(0, 1)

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

    // Give back `tile` for the scouted one.
    private fun Session.swap(tile: LandTile) {
        val card = land.scout!!
        land.exchange(card, card.swaps.first { it.x == tile.x && it.y == tile.y })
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
        land.buy(land.scout!!)
        assertTrue(land.busy)
        session.settle()
        assertTrue(!land.busy && far in session.owned && session.saved)
        assertEquals(far, land.opened?.tile)
        assertFalse(land.opened!!.swapped)
        val relief = land.scout!!.relief!!
        assertEquals(mine, land.scout!!.tile)
        // Undo cannot take a purchase back.
        assertFalse(session.canUndo)
        assertTrue(session.notes.isEmpty())
        // The card of another tile leaves the way out open.
        session.scout(LandTile(1, 1))
        assertNull(land.scout!!.relief)
        session.scout(mine)
        assertEquals(relief, land.scout!!.relief)
        land.advance(land.scout!!)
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
        land.buy(land.scout!!)
        session.settle()
        val before = session.owned
        val site = land.scout!!.relief!!.site
        session.swap(far)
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

    // The button stays on screen until the town without the swap shows, and
    // an older edit waits behind the swap.
    @Test
    fun `two taps on undo take back the exchange alone`() = checking {
        val session = town("level-4")
        val land = session.land
        val before = session.owned
        fun plan(areas: String) =
            session.enqueue { session.commit { it.setAreas(areas, session.map!!.snapshot.revision).isEmpty() } }
        plan("""[{"id":1,"name":"West","parent":0,"market":0,"cells":[[0,0]]}]""")
        session.settle()
        session.scout(LandTile(0, -1))
        session.swap(spare)
        session.settle()
        repeat(2) { land.undoExchange() }
        session.settle()
        assertEquals(before, session.owned)
        assertTrue("West" in session.map!!.snapshot.townPins && session.canUndo && !land.busy)

        // An edit already in the queue goes on top of the swap. Both stay.
        session.scout(LandTile(0, -1))
        session.swap(spare)
        session.settle()
        plan("[]")
        land.undoExchange()
        session.settle()
        assertEquals(before - spare + LandTile(0, -1), session.owned)
        assertFalse("West" in session.map!!.snapshot.townPins)
    }

    @Test
    fun `quick taps act once and on the tile that is shown`() = checking {
        val session = town()
        val land = session.land
        val before = session.owned
        session.scout(far)
        val shown = land.scout!!
        // The card of another tile is on its way.
        land.select(LandTile(1, 1))
        land.buy(shown)
        session.settle()
        assertEquals(LandTile(1, 1), land.scout?.tile)
        assertTrue(session.owned == before && session.map!!.tileTokens == 1 && !land.busy)

        session.scout(far)
        repeat(2) { land.scout?.let(land::buy) }
        session.settle()
        assertEquals(before + far, session.owned)
        assertTrue(land.refusal.isEmpty() && land.opened?.tile == far)
        // A tap for a card that has gone does nothing.
        land.advance(shown)
        session.settle()
        assertEquals(before + far, session.owned)

        repeat(2) { land.scout?.let(land::advance) }
        session.settle()
        assertEquals(before + far + mine, session.owned)
        session.scout(LandTile(1, 1))
        assertEquals(1u, land.scout!!.owed)
    }

    @Test
    fun `two taps on a swap make one`() = checking {
        val session = town()
        val land = session.land
        session.scout(far)
        land.scout?.let(land::buy)
        session.settle()
        val before = session.owned
        repeat(2) { session.swap(far) }
        session.settle()
        assertEquals(before - far + mine, session.owned)
        assertTrue(session.notes.size == 1 && land.refusal.isEmpty())
    }

    // Buying land beyond the swapped tile cannot be undone, and then the
    // swap cannot either. The player reads why.
    @Test
    fun `a refused undo says why`() = checking {
        val session = town("level-4")
        val land = session.land
        val taken = LandTile(0, -1)
        session.scout(taken)
        session.swap(spare)
        session.settle()
        session.scout(LandTile(0, -2))
        land.buy(land.scout!!)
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
        land.buy(land.scout!!)
        session.settle()
        assertEquals("The town changed. Scout the tile again.", land.refusal)
        assertTrue(land.scout!!.tile == far && land.scout!!.revision > revision)
        assertNull(land.opened)
        assertFalse(far in session.owned)
        // The next try works, and clears the reason.
        land.buy(land.scout!!)
        session.settle()
        assertTrue(far in session.owned && land.refusal.isEmpty())
    }

    // The town needs its mine again after the undo, so the way out comes back.
    @Test
    fun `the way out is offered again once the exchange is undone`() = checking {
        val session = town()
        val land = session.land
        session.scout(far)
        land.buy(land.scout!!)
        session.settle()
        val relief = land.scout!!.relief!!
        session.swap(far)
        session.settle()
        land.close()
        land.open()
        session.settle()
        assertTrue(land.scout == null && land.opened!!.swapped)
        land.undoExchange()
        session.settle()
        assertEquals(relief, land.scout?.relief)
        assertFalse(land.busy)
    }

    // The dot, its name and its street show clear of the card and the bars,
    // on any screen and from any zoom, until the player moves the map.
    @Test
    fun `a site shows clear of its card until the map moves`() = checking {
        val session = town()
        val land = session.land
        session.scout(mine)
        val site = land.scout!!.sites.first()
        val screens = listOf(
            Point(411.0, 891.0) to Bounds(35.0, 640.0, 375.0, 760.0),
            Point(891.0, 411.0) to Bounds(543.0, 200.0, 883.0, 330.0),
            Point(640.0, 320.0) to Bounds(338.0, 110.0, 632.0, 240.0),
            Point(1280.0, 800.0) to Bounds(470.0, 560.0, 810.0, 680.0))
        for ((size, card) in screens) for (zoom in listOf(0.3, 2.0, 8.0)) {
            val center = Point(size.x / 2, size.y / 2)
            session.camera = Camera(0.0, 0.0, zoom)
            land.locate(site)
            land.fit(card, center)
            val camera = session.camera!!
            fun at(x: Float, y: Float) =
                Point(center.x + (x - camera.x) * camera.zoom, center.y + (y - camera.y) * camera.zoom)
            val dot = at(site.x, site.y)
            val radius = maxOf(10 * camera.zoom, 7.0)
            // Two lines of the largest text below the dot.
            var mark = Bounds(dot.x - 115, dot.y - radius, dot.x + 115, dot.y + radius + 64)
            for (i in site.street.indices step 2) {
                val end = at(site.street[i], site.street[i + 1])
                mark = mark.union(Bounds(end.x, end.y, end.x, end.y))!!
            }
            assertFalse(mark.intersects(card), "$size $zoom $mark")
            assertTrue(
                mark.minX >= 0 && mark.maxX <= size.x && mark.minY >= 56 && mark.maxY < card.maxY, "$size $zoom $mark")
            // Another size of the card fits the site again, but not after a pan.
            land.fit(card.offset(-10.0, -10.0), center)
            assertTrue(session.camera != camera)
            val panned = Camera(5.0, 5.0, 1.0)
            session.camera = panned
            land.fit(card, center)
            assertEquals(panned, session.camera)
        }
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
