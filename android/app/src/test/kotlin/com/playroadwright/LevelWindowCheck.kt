package com.playroadwright

import android.os.SystemClock
import android.view.MotionEvent
import androidx.activity.ComponentDialog
import com.playroadwright.game.Source
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.StartMap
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

    private fun Picture.assertPlays() {
        val held = tick
        Picture.run("the clock to go on") { tick > held }
        assertEquals(Playback.Speed.FASTEST, session.speed)
        session.playing = false
    }

    private fun Picture.assertPaused() {
        settle()
        assertFalse(shows)
        assertHeldAt(tick)
    }

    private fun Picture.assertHeldAt(at: ULong) {
        pass()
        assertEquals(at, tick)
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
        click(words { it.startsWith("Level 5 goals") }!!)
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
        open(grown("level-4"))
        session.playing = false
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

    @Test fun `a midnight under the window keeps its day card`() = app {
        open(grown("day-12"))
        session.playing = false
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
        open(grown("day-12"))
        session.playing = false
        settle()
        for (first in listOf("Town overview", "Level 10")) {
            click("Menu")
            click(first)
            Picture.run("$first to open") { words { it == "Goals" } != null }
            settle()
            bringUp("Review traffic")
            click("Review traffic")
            Picture.run("the traffic to show") { words { it == "Lane delay" } != null }
            settle()
            click("Lane delay")
            settle()
            assertNull(model.sheets.shown)
            assertFalse("The menu is still open after $first", model.menu)
            model.progress.layers.showLayer(null)
            settle()
        }
    }

    private fun Picture.bringUp(label: String) {
        val screen = activity.resources.configuration
        val x = screen.screenWidthDp / 2f
        repeat(15) {
            if (words { it == label } != null && !find(label).second.boundsInRoot.isEmpty) return
            drag(x, screen.screenHeightDp * 0.75f, x, screen.screenHeightDp * 0.4f, steps = 30)
        }
        error("\"$label\" never came into sight")
    }
}
