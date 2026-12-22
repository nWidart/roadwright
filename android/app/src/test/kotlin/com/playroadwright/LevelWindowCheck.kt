package com.playroadwright

import android.os.SystemClock
import android.view.MotionEvent
import androidx.activity.ComponentDialog
import com.playroadwright.game.Source
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.transit.buses
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.shadows.ShadowDialog

// The window of a new level holds the clock while it shows, as on the web,
// and closes only by Continue, Back or one of its buttons. A step that a
// sheet takes leaves the map clear of the menu.
class LevelWindowCheck : Pictures() {
    private val Picture.shows: Boolean get() = words { it == "Continue" } != null
    private val Picture.tick: ULong get() = session.status!!.tick

    // Play at the fastest speed to the level this town is about to reach.
    private fun Picture.reach() {
        open(grown("level-4"))
        session.play(Playback.Speed.FASTEST)
        Picture.run("the window of the new level") { shows }
        assertHeld()
    }

    // Ten steps would pass in this time.
    private fun Picture.pass() {
        val end = System.nanoTime() + 250_000_000
        Picture.run("some time to pass") { System.nanoTime() > end }
    }

    private fun Picture.assertHeld() {
        pass()
        val held = tick
        pass()
        assertEquals(held, tick)
        assertTrue(shows)
    }

    private fun Picture.assertGoesOn() {
        val held = tick
        Picture.run("the clock to go on") { tick > held }
    }

    private fun Picture.assertPlays() {
        assertGoesOn()
        assertEquals(Playback.Speed.FASTEST, session.speed)
        session.playing = false
    }

    private fun Picture.assertPaused() {
        settle()
        assertFalse(shows)
        val held = tick
        pass()
        assertEquals(held, tick)
        assertFalse(session.playing)
    }

    private fun back() = (ShadowDialog.getLatestDialog() as ComponentDialog).onBackPressedDispatcher.onBackPressed()

    @Test fun `Continue lets the clock go on`() = app {
        reach()
        click("Continue")
        assertPlays()
    }

    @Test fun `Back lets the clock go on`() = app {
        reach()
        back()
        Picture.run("the window to close") { !shows }
        assertPlays()
    }

    @Test fun `each button lets the clock go on`() = app {
        reach()
        clickStart("Level 5 goals")
        Picture.run("the goals to open") { model.sheets.shown != null && !shows }
        model.sheets.close()
        assertPlays()
    }

    @Test fun `a new building stops the clock only by its tool`() = app {
        reach()
        click(words { " ×" in it }!!)
        Picture.run("the building tool to open") { session.tool != null }
        session.stopDrawing()
        assertPlays()
    }

    @Test fun `another town does not stay held`() = app {
        reach()
        session.load(Source.New(StartMap.Seed(3u), "Another"))
        Picture.run("the other town to open") { !session.loading && session.slots.first().title == "Another" }
        settle()
        assertFalse(shows)
        session.play(Playback.Speed.FASTEST)
        assertPlays()
    }

    @Test fun `a paused town stays paused`() = app {
        play("level-4")
        step(14)
        assertTrue(shows)
        model.stop()
        click("Continue")
        assertPaused()
    }

    // Leaving the app pauses the town, with or without the window.
    @Test fun `a town left with its window open comes back paused`() = app {
        reach()
        model.stop()
        settle()
        assertTrue(shows)
        click("Continue")
        assertPaused()
    }

    @Test fun `a tap beside the window leaves it open`() = app {
        reach()
        val dialog = ShadowDialog.getLatestDialog()
        val now = SystemClock.uptimeMillis()
        for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            dialog.onTouchEvent(MotionEvent.obtain(now, now, action, -50f, -50f, 0))
        }
        assertHeld()
    }

    // The clock stops only while the window is on the screen. What hides
    // the window lets the clock go on, and it holds again once back.
    @Test fun `a sheet that hides the window does not leave the clock held`() = app {
        open(grown("level-4"))
        click("Menu")
        click("Town overview")
        waitFor("Goals")
        session.play(Playback.Speed.FASTEST)
        Picture.run("the new level") { model.progress.visibleLevelUp != null }
        assertGoesOn()
        assertFalse(shows)
        model.sheets.close()
        Picture.run("the window of the new level") { shows }
        assertHeld()
        model.sheets.show {}
        Picture.run("the sheet to hide the window") { !shows }
        assertGoesOn()
        model.sheets.close()
        Picture.run("the window to come back") { shows }
        assertHeld()
        click("Continue")
        assertPlays()
    }

    // The bus tool does not stop the clock by itself until it draws.
    @Test fun `a tool that hides the window does not leave the clock held`() = app {
        reach()
        session.buses()
        Picture.run("the tool to hide the window") { !shows }
        assertGoesOn()
        session.stopDrawing()
        Picture.run("the window to come back") { shows }
        assertHeld()
    }

    @Test fun `the window shows over an open menu`() = app {
        open(grown("level-4"))
        click("Menu")
        session.play(Playback.Speed.FASTEST)
        Picture.run("the window of the new level") { shows }
        assertHeld()
        click("Continue")
        assertPlays()
    }

    @Test fun `the window shows with another dialog`() = app {
        open(grown("level-4"))
        session.error = "Something else"
        Picture.run("the other dialog") { words { it == "Something else" } != null }
        session.play(Playback.Speed.FASTEST)
        Picture.run("the window of the new level") { shows }
        assertHeld()
        // Back goes to the window on top, which is the one of the level.
        back()
        Picture.run("the window to close") { !shows }
        assertNotNull(words { it == "Something else" })
        assertGoesOn()
        session.error = null
        assertPlays()
    }

    @Test fun `a midnight under the window keeps its day card`() = app {
        play("day-12")
        step(1801)
        val day = model.progress.visibleDay
        assertNotNull(day)
        step(1833)
        assertTrue(shows)
        assertNull(model.progress.visibleDay)
        click("Continue")
        settle()
        assertEquals(day, model.progress.visibleDay)
    }

    // Each way from the menu to the traffic ends on a clear map.
    @Test fun `a step from a second overview closes the menu`() = app {
        play("day-12")
        for (first in listOf("Town overview", "Level 10")) {
            click("Menu")
            click(first)
            waitFor("Goals")
            scrollTo("Review traffic")
            click("Review traffic")
            waitFor("Lane delay")
            click("Lane delay")
            settle()
            assertNull(model.sheets.shown)
            assertFalse("The menu is still open after $first", model.menu)
            model.progress.layers.showLayer(null)
            settle()
        }
    }
}
