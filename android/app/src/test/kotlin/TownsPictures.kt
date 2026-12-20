package com.playroadwright

import androidx.compose.ui.semantics.SemanticsProperties
import com.playroadwright.game.Source
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertThrows
import org.junit.Test
import org.robolectric.annotation.Config

// The menu, the town library, new games, copies and the sandbox.
class TownsPictures : Pictures() {
    @Test fun menu() = picture("menu") { click("Menu") }

    @Test
    @Config(qualifiers = "+land")
    fun menuLandscape() = picture("menu-landscape") { click("Menu") }

    // The Menu button waits while a town loads, as the iOS bar does. A long
    // run of steps keeps the town's worker busy, so the load waits behind
    // it while the screen draws a frame.
    @Test fun menuWaitsForLoad() = app {
        session.playing = false
        session.step(UShort.MAX_VALUE.toInt())
        session.load(Source.Resume)
        Picture.frames(Duration.ofMillis(16))
        assertTrue(session.loading)
        assertTrue(SemanticsProperties.Disabled in find("Menu").second.config)
        settle()
        assertFalse(SemanticsProperties.Disabled in find("Menu").second.config)
    }

    // Settings shows always, as on iOS, and holds the sound settings.
    @Test fun settings() = picture("settings") {
        click("Menu")
        click("Settings")
        find("Sound & haptics")
    }

    // Fit town forgets the view, and the town fits the screen again.
    @Test fun fitTown() = app {
        click("Menu")
        click("Fit town")
        assertNull(session.camera)
        assertFalse(model.menu)
    }

    @Test fun towns() = picture("towns") {
        click("Menu")
        click("Saved games")
    }

    // A named copy shows below the current town, which keeps autosaving.
    @Test fun townsCopy() = picture("towns-copy") {
        click("Menu")
        click("Saved games")
        click("Save a copy")
        click("Save copy")
        assertEquals(listOf("River crossing", "River crossing copy"), session.slots.map { it.title })
    }

    // The note names the copy only once it is saved, and goes with it.
    @Test fun townsCopyNote() = app {
        val note = "Saved “River crossing copy” below. Autosave stays here."
        click("Menu")
        click("Saved games")
        assertThrows(IllegalStateException::class.java) { click(note) }
        click("Save a copy")
        click("Save copy")
        click(note)
        click("Delete River crossing copy from this device")
        click("Delete local save")
        assertEquals(listOf("River crossing"), session.slots.map { it.title })
        assertThrows(IllegalStateException::class.java) { click(note) }
    }

    @Test fun townsRename() = picture("towns-rename") {
        click("Menu")
        click("Saved games")
        click("Rename town")
    }

    @Test fun townsExport() = picture("towns-export") {
        click("Menu")
        click("Saved games")
        click("Export River crossing")
    }

    @Test fun townsDelete() = picture("towns-delete") {
        session.saveCopy("Old plan")
        click("Menu")
        click("Saved games")
        click("Delete Old plan from this device")
    }

    @Test fun newGame() = picture("new-game") {
        click("Menu")
        click("Saved games")
        click("New game")
    }

    @Test
    @Config(qualifiers = "+land")
    fun townsLandscape() = picture("towns-landscape") {
        click("Menu")
        click("Saved games")
    }

    // A turned phone shows New game only once the library scrolls up.
    @Test
    @Config(qualifiers = "+land")
    fun newGameLandscape() = picture("new-game-landscape") {
        click("Menu")
        click("Saved games")
        drag(450f, 360f, 450f, 60f)
        click("New game")
        assertTrue(model.sheets.shown != null)
    }

    // A new game opens, and its name goes to the top of the library.
    @Test fun newGameStarts() = app {
        click("Menu")
        click("Saved games")
        click("New game")
        click("Freight district")
        click("Start game")
        assertEquals("Freight district", session.slots.first().title)
        assertEquals(2, session.slots.size)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    @Test fun practice() = picture("practice") {
        click("Menu")
        click("All-tools copy")
    }

    // The copy opens with every tool. The town it came from stays.
    @Test fun practiceOpens() = app {
        click("Menu")
        click("All-tools copy")
        click("Create and open copy")
        assertEquals(listOf("River crossing copy", "River crossing"), session.slots.map { it.title })
        assertEquals(5u, session.status?.level)
        assertTrue(session.status?.freeBuild == true)
    }

    // System Back from the all-tools sheet goes back to the library, as
    // Cancel does.
    @Test fun practiceBack() = app {
        showTowns(model)
        click("All-tools copy")
        activity.onBackPressedDispatcher.onBackPressed()
        click("Save a copy")
        assertTrue(model.sheets.shown != null)
    }

    @Test fun sandboxAsk() = picture("sandbox-ask") {
        click("Menu")
        click("Start sandbox")
    }

    // The balance says Sandbox, and the menu offers only the way out.
    @Test fun sandbox() = picture("sandbox") {
        click("Menu")
        click("Start sandbox")
        click("Start sandbox")
        assertTrue(session.sandbox)
        click("Menu")
    }

    @Test fun sandboxLeaves() = app {
        session.load(Source.Sandbox)
        settle()
        click("Menu")
        click("Exit sandbox")
        click("Exit sandbox")
        assertFalse(session.sandbox)
        assertEquals(listOf("River crossing"), session.slots.map { it.title })
    }

    // Settings has no section yet, so the menu has no row for it. The
    // sound track adds the first one.
    @Test fun settingsHidden() = app {
        click("Menu")
        assertThrows(IllegalStateException::class.java) { click("Settings") }
    }
}
