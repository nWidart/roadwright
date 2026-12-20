package com.playroadwright

import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.game.CommuteFeedback
import com.playroadwright.game.Point
import com.playroadwright.game.Source
import com.playroadwright.game.Stroke
import com.playroadwright.game.street
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.CommuteSample

// The level button, the goals, the town overview with its accounts, the
// banners above the bar and the map tiles.
class ProgressPictures : Pictures() {
    // The sheets read the town on the worker's thread, which settle() does
    // not wait for. Wait until the sheet shows these words.
    private fun Picture.waitFor(text: String, match: (String) -> Boolean = { it == text }) {
        Picture.run("\"$text\" to show") { shows(activity.window.decorView, match) }
        settle()
    }

    private fun shows(view: View, match: (String) -> Boolean): Boolean = when (view) {
        is ViewRootForTest -> {
            view.updateSemanticsForTest()
            view.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false).any { node ->
                node.config.getOrNull(SemanticsProperties.Text)?.any { match(it.text) } == true
            }
        }
        is ViewGroup -> (0 until view.childCount).any { shows(view.getChildAt(it), match) }
        else -> false
    }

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
        assertNotNull(model.progress.reward)
    }

    @Test fun levelButton() = picture("progress-level-button")

    @Test fun goals() = picture("progress-goals") {
        click("Level 1")
        waitFor("Goals")
    }

    @Test fun overview() = picture("progress-overview") {
        click("Menu")
        click("Town overview")
        waitFor("City level 1")
    }

    // The level button stays with the menu open, and a goal step taken in
    // the overview closes the menu with the sheet, as on iOS.
    // A sandbox shows its note in place of free build and the accounts.
    @Test fun overviewSandbox() = picture("progress-overview-sandbox") {
        session.load(Source.Sandbox)
        settle()
        click("Menu")
        click("Town overview")
        waitFor("Sandbox · Free roads and buses. No earnings or saves. Choose Exit sandbox to return.")
    }

    // Run the clock opens no tool, so only the step closes the menu.
    @Test fun overviewStepClosesMenu() = app {
        session.playing = false
        bridge()
        click("Menu")
        assertEquals(1u, model.progress.visibleLevel)
        click("Town overview")
        waitFor("Run the clock")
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
        waitFor("City level 1")
    }

    // The bridge stands and the first workers drive across it.
    @Test fun dayReport() = picture("progress-day-report") {
        bridge()
        step(1801)
        assertNotNull(model.progress.visibleDay)
    }

    @Test fun reward() = picture("progress-reward") {
        levelTwo()
        waitFor("Next · …") { it.startsWith("Next · ") }
    }

    @Test fun land() = picture("progress-land") {
        levelTwo()
        click("Expand map")
        click("Tile B4")
    }

    @Test
    @Config(qualifiers = "+land")
    fun landLandscape() = picture("progress-land-landscape") {
        levelTwo()
        click("Expand map")
    }

    // A week of days, then the accounts and the history of the last one.
    private fun Picture.accounts() {
        bridge()
        step(7 * 2400 + 1801)
        model.progress.daily = null
        showOverview(model.progress, model.sheets)
        waitFor("Town accounts")
        click("Town accounts")
        waitFor("History")
    }

    @Test fun accounts() = picture("progress-accounts") { accounts() }

    // The same accounts, scrolled to the bars of the last seven days.
    @Test fun accountsHistory() = picture("progress-accounts-history") {
        accounts()
        drag(200f, 820f, 200f, 470f)
    }

    @Test fun trafficFirst() = picture("progress-commute-details") {
        bridge()
        step(1801)
        model.progress.daily = null
        model.progress.commutes = commuters
        settle()
        click("Road edit · 4 repeat commuters")
        waitFor("Commutes and deliveries")
    }

    @Test fun commutes() = picture("progress-commutes") { model.progress.commutes = commuters }

    @Test fun freeBuild() = picture("progress-free-build") {
        showOverview(model.progress, model.sheets)
        waitFor("Free build for this town")
        click("Free build for this town")
        assertEquals(true, session.status?.freeBuild)
    }
}
