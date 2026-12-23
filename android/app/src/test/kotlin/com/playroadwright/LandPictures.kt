package com.playroadwright

import com.playroadwright.game.land.LandTile
import com.playroadwright.game.towns.Camera
import com.playroadwright.land.showLand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// The map tiles of a made-up town: scouting a tile, the warning before a
// bad purchase, the advance that makes up for it, swapping a tile and the
// site on the map. The town has one token, and a copper mine with no site.
class LandPictures : Pictures() {
    private fun Picture.land(town: String = "last-token") {
        play(town)
        showLand(model.progress, model.sheets)
        waitFor("Tap a + to scout the land next to your town.")
    }

    private fun Picture.scout(x: Int, y: Int) {
        click("Tile ($x, $y)")
        settle()
        assertEquals(LandTile(x, y).coordinates, session.land.scout?.title?.removePrefix("Tile "))
    }

    // Buy the tile that Rust warns about, the last token spent.
    private fun Picture.stranded() {
        land()
        scout(-1, 1)
        scrollTo("Unlock anyway · 1 token")
        click("Unlock anyway · 1 token")
        waitFor("Copper mine needs a site")
        settle()
    }

    @Test fun open() = picture("land-tiles") { land() }

    @Test fun scouted() = picture("land-scout") {
        land()
        scout(-1, -1)
    }

    @Test fun warned() = picture("land-warning") {
        land()
        scout(-1, 1)
    }

    // The warning leads to the tile it is about, and a site on that tile to
    // the map, with a way back to the card.
    @Test fun site() = app {
        land()
        scout(-1, 1)
        scrollTo("Show tile (-1, -1)")
        click("Show tile (-1, -1)")
        waitFor("Fishing harbour")
        scrollTo("Copper mine")
        click("Copper mine")
        settle()
        assertNull(model.sheets.shown)
        assertEquals("Copper mine", session.land.site?.model)
        take("land-site")
        click("Back to tile (-1, -1)")
        settle()
        assertNotNull(model.sheets.shown)
        assertNull(session.land.site)
        find("Unlock tile · 1 token")
    }

    @Test fun advance() = picture("land-advance") { stranded() }

    @Test fun advanced() = picture("land-advance-site") {
        stranded()
        click("Take land advance")
        settle()
        assertNull(model.sheets.shown)
        find("Build a two-way street along the line, then connect it to town.")
    }

    // The next level repays the advance before it gives a token.
    @Test fun owed() = picture("land-owed") {
        stranded()
        click("Take land advance")
        settle()
        click("Map tiles")
        waitForStart("Tap a +")
        find("The next city level repays the token your town owes.")
    }

    @Test fun exchange() = app {
        stranded()
        scrollTo("Exchange an empty outer tile")
        click("Exchange an empty outer tile")
        scrollTo("Swap (-1, 1) for (-1, -1)")
        take("land-exchange")
        click("Swap (-1, 1) for (-1, -1)")
        settle()
        assertNull(model.sheets.shown)
        assertTrue(session.canUndo)
        click("Map tiles")
        waitFor("Undo the exchange")
        take("land-exchanged")
        click("Undo the exchange")
        settle()
        assertNull(session.land.opened)
        assertTrue(session.canRedo)
    }

    // The site of the new tile shows on the map, so the sheet goes away
    // under the finger. A second quick tap must not press what it covered.
    @Test fun exchangeTwice() = app {
        val (undoX, undoY) = middle("Undo")
        stranded()
        scrollTo("Exchange an empty outer tile")
        click("Exchange an empty outer tile")
        scrollTo("Swap (-1, 1) for (-1, -1)")
        val (x, y) = middle("Swap (-1, 1) for (-1, -1)")
        tapAtOnce(x, y)
        Picture.run("the site") { model.sheets.shown == null }
        tapAtOnce(undoX, undoY)
        settle()
        assertTrue(session.canUndo)
        assertNotNull(session.land.opened)
        // The next tap works again.
        click("Undo")
        assertTrue(session.canRedo)
    }

    @Test
    @Config(qualifiers = "+land")
    fun landscape() = picture("land-warning-landscape") {
        land()
        scout(-1, 1)
    }

    @Test
    @Config(qualifiers = "+land")
    fun siteLandscape() = picture("land-site-landscape") {
        land()
        scout(-1, -1)
        scrollTo("Copper mine")
        click("Copper mine")
        settle()
        assertNotNull(session.land.site)
    }

    // A small phone at the largest font, with the map close in.
    @Test
    @Config(qualifiers = "w640dp-h320dp-land-xhdpi", fontScale = 2f)
    fun siteClose() = picture("land-site-close") {
        land()
        scout(-1, -1)
        session.camera = Camera(0.0, 0.0, 8.0)
        scrollTo("Copper mine")
        click("Copper mine")
        settle()
        assertTrue(session.camera!!.zoom < 8.0)
    }

    @Test
    @Config(fontScale = 2f)
    fun large() = picture("land-warning-largest-font") {
        land()
        scout(-1, 1)
    }

    @Test
    @Config(fontScale = 2f)
    fun siteLarge() = picture("land-site-largest-font") {
        land()
        scout(-1, -1)
        scrollTo("Copper mine")
        click("Copper mine")
        settle()
        assertNotNull(session.land.site)
    }
}
