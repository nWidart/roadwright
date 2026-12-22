package com.playroadwright

import com.playroadwright.game.Source
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.roads.street
import com.playroadwright.progression.showOverview
import com.playroadwright.settings.showSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.CommuteSample

// The level button, the goals, the town overview with City finances, the
// banners above the bar and the map tiles.
class ProgressPictures : Pictures() {
    // Build the street across the river, as a player would with two taps.
    private val commuters = CommuteFeedback.Showing(CommuteSample(count = 4u, before = 42f, after = 31f, faster = 3u))

    private fun Picture.bridge() {
        session.street()
        settle()
        session.touch(Stroke(Point(130.0, 400.0), 1.0), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.0), ended = true)
        settle()
        session.stopDrawing()
        settle()
        assertTrue(session.canUndo)
    }

    // Play River crossing on to level 2.
    private fun Picture.levelTwo() {
        bridge()
        step(6000)
        assertEquals(2u, session.status?.level)
        assertNotNull(model.progress.levelUp)
    }

    @Test fun levelButton() = picture("progress-level-button")

    @Test fun goals() = picture("progress-goals") {
        click("Level 1")
        waitFor("Goals")
    }

    @Test fun overview() = picture("progress-overview") {
        click("Menu")
        click("Town overview")
        waitFor("Jobs filled")
    }

    // The level button stays with the menu open, and a goal step taken in
    // the overview closes the menu with the sheet, as on iOS.
    // A sandbox has no money and no goals. It says how fast it grows.
    @Test fun overviewSandbox() = picture("progress-overview-sandbox") {
        session.load(Source.Sandbox)
        settle()
        click("Menu")
        click("Town overview")
        waitFor("Statistics")
        find("Waiting for commutes or deliveries.")
        assertNull(words { it == "City finances" })
    }

    // Run the clock opens no tool, so only the step closes the menu.
    @Test fun overviewStepClosesMenu() = app {
        session.playing = false
        bridge()
        click("Menu")
        assertEquals(1u, model.progress.visibleLevel)
        click("Town overview")
        waitFor("Run the clock")
        scrollTo("Run the clock")
        click("Run the clock")
        settle()
        assertTrue(session.playing)
        assertNull(model.sheets.shown)
        assertFalse(model.menu)
    }

    @Test
    @Config(qualifiers = "+land")
    fun overviewLandscape() = picture("progress-overview-landscape") {
        showOverview(model.progress, model.sheets)
        waitFor("Jobs filled")
    }

    // The bridge stands and the first workers drive across it.
    @Test fun dayReport() = picture("progress-day-report") {
        bridge()
        step(1801)
        assertNotNull(model.progress.visibleDay)
    }

    @Test fun reward() = picture("progress-reward") {
        levelTwo()
        find("Continue")
    }

    @Test fun land() = picture("progress-land") {
        levelTwo()
        clickStart("Expand map")
        waitForTag("Land picture")
        click("Tile B4")
    }

    @Test
    @Config(qualifiers = "+land")
    fun landLandscape() = picture("progress-land-landscape") {
        levelTwo()
        clickStart("Expand map")
        waitForTag("Land picture")
    }

    // A week of days, then City finances and the history of the last one.
    private fun Picture.accounts() {
        bridge()
        step(7 * 2400 + 1801)
        model.progress.daily = null
        showOverview(model.progress, model.sheets)
        waitFor("City finances")
        scrollTo("City finances")
        click("City finances")
        waitFor("History")
    }

    @Test fun accounts() = picture("progress-accounts") { accounts() }

    // The same accounts, scrolled to the bars of the last seven days.
    @Test fun accountsHistory() = picture("progress-accounts-history") {
        accounts()
        drag(200f, 820f, 200f, 470f)
    }

    @Test fun commutes() = picture("progress-commutes") { model.progress.commutes = commuters }

    @Test fun freeBuild() = picture("progress-free-build") {
        showSettings(model)
        scrollTo("Free build")
        click("Free build")
        assertEquals(true, session.status?.freeBuild)
    }
}
