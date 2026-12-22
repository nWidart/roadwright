package com.playroadwright

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.game.Source
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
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

// The town overview of a made-up town in its evening rush, and what must
// hold while it is open: rows that stay in their place, a layer for each
// number and TalkBack where a banner leads.
class OverviewPictures : Pictures() {
    // Half past midnight, with a queue, a day that ended and two readings.
    private fun Picture.rush() {
        play("day-12")
        step(1860)
        model.progress.daily = null
        settle()
    }

    private fun Picture.overview() {
        rush()
        showOverview(model.progress, model.sheets)
        waitFor("Jobs filled")
    }

    @Test fun queue() = picture("overview-queue") { overview() }

    @Test fun lower() = picture("overview-lower") {
        overview()
        scrollTo("Worst junctions")
    }

    @Test
    @Config(qualifiers = "+land")
    fun landscape() = picture("overview-queue-landscape") { overview() }

    @Test
    @Config(qualifiers = "w320dp-h640dp-port-xhdpi")
    fun small() = picture("overview-numbers-small-phone") {
        overview()
        scrollTo("Yesterday")
    }

    // Every part of the page at the largest font, down to the goals.
    private fun Picture.whole(name: String) {
        overview()
        take("$name-queue")
        for ((part, words) in listOf("numbers" to row("Jobs filled").name!!, "day" to "Workers on time", "links" to "Statistics", "roads" to "Road report")) {
            scrollTo(words)
            take("$name-$part")
        }
    }

    @Test
    @Config(fontScale = 2f)
    fun largest() = app { whole("overview-largest-font") }

    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun largestLandscape() = app { whole("overview-landscape-largest-font") }

    // The row of a number, which TalkBack reads as one button by one name.
    private fun Picture.row(title: String): SemanticsNode =
        heardNodes().single { it.name?.startsWith("$title, ") == true }

    private val SemanticsNode.name: String?
        get() = config.getOrNull(SemanticsProperties.ContentDescription)?.singleOrNull()

    private fun Picture.tapRow(title: String) = click(row(title).name!!)

    @Test fun numberOn() = picture("overview-number-on") {
        overview()
        tapRow("Average trip")
        assertNull(model.sheets.shown)
        assertEquals(MapLayer.FLOW, model.progress.layers.shownLayer)
        showOverview(model.progress, model.sheets)
        waitFor("On the map. Tap to hide.")
        val row = row("Average trip")
        assertEquals("On the map", row.config.getOrNull(SemanticsProperties.StateDescription))
        assertEquals("Hide on the map", row.config[SemanticsActions.OnClick].label)
        val other = row("Happiness")
        assertNull(other.config.getOrNull(SemanticsProperties.StateDescription))
        assertEquals("Show on the map", other.config[SemanticsActions.OnClick].label)
    }

    @Test fun numberTwice() = app {
        overview()
        click("Done")
        click("Menu")
        for (layer in listOf(MapLayer.USAGE, null)) {
            showOverview(model.progress, model.sheets)
            waitFor("On the road")
            tapRow("On the road")
            assertEquals(layer, model.progress.layers.shownLayer)
            assertNull(model.sheets.shown)
            // The way to the map is clear of the menu too.
            assertFalse(model.menu)
        }
    }

    // Homes grow while the player reads. The queue stays where it is, and
    // so does every row under it.
    @Test fun growthMovesNothing() = app {
        overview()
        val queue = words { it.endsWith("from the south") }!!
        fun tops() = listOf("Happiness", "Jobs filled").map { row(it).positionInRoot.y }
        val before = tops()
        val map = session.map
        repeat(60) { if (session.map === map) step(100) }
        assertTrue("Nothing grew", session.map !== map)
        waitFor("The clock to follow") { it.startsWith(session.status!!.clock) }
        find(queue)
        assertEquals(before, tops())
        // An edit takes the queue away.
        model.progress.setFreeBuild(true)
        settle()
        Picture.run("the queue to go") { words { it == queue } == null }
    }

    // The road report of a made-up town, and where TalkBack goes.

    private fun Picture.focused(label: String) = heardNodes().any {
        it.config.getOrNull(SemanticsProperties.Focused) == true &&
            it.config.getOrNull(SemanticsProperties.Text)?.any { words -> words.text == label } == true
    }

    @Test fun dayBanner() = app {
        play("day-12")
        step(1801)
        click(model.progress.daily!!.report.note!!.text)
        waitFor("Road report")
        Picture.run("TalkBack to reach the report") { focused("Road report") }
        assertFalse(find("Road report").second.boundsInRoot.isEmpty)
        assertNotNull(words { it.startsWith("Last rush · ") })
    }

    @Test fun foldedReportStaysFolded() = app {
        play("day-12")
        step(1801)
        click(model.progress.daily!!.report.note!!.text)
        waitForStart("Last rush · ")
        Picture.run("TalkBack to reach the report") { focused("Road report") }
        click("Road report")
        fun folded() = words { it.startsWith("Last rush · ") } == null
        assertTrue(folded())
        val map = session.map
        repeat(60) { if (session.map === map) step(100) }
        assertTrue("Nothing grew", session.map !== map)
        waitFor("The clock to follow") { it.startsWith(session.status!!.clock) }
        assertTrue(folded())
        // Nor does a page that opened from here change it.
        drag(200f, 600f, 200f, 760f, steps = 30)
        click("City finances")
        click("Back")
        waitFor("Road report")
        assertTrue(folded())
    }

    @Test fun commuteBanner() = picture("progress-commute-details") { compare() }

    @Test
    @Config(fontScale = 2f)
    fun commuteBannerLarge() = picture("progress-commute-details-largest-font") { compare() }

    private fun Picture.compare() {
        // Play a day, change a road and play on until trips repeat.
        play("level-3")
        model.progress.setFreeBuild(true)
        step(2400)
        edit()
        repeat(8) { if (model.progress.commutes !is CommuteFeedback.Showing) step(600) }
        model.progress.closeLevelUp()
        model.progress.daily = null
        settle()
        clickStart("Road edit · ")
        waitFor("Road report")
        val change = words { " repeat commutes · " in it }!!
        Picture.run("TalkBack to reach the comparison") { focused(change) }
        assertFalse(focused("Road report"))
        assertFalse(find(change).second.boundsInRoot.isEmpty)
    }

    private fun Picture.edit() {
        val road = session.map!!.roads.first().line
        session.street()
        session.touch(Stroke(Point(road[0].toDouble(), road[1].toDouble()), 1.0), ended = true)
        session.touch(Stroke(Point(road[0] - 60.0, road[1] + 60.0), 1.0), ended = true)
        settle()
        session.stopDrawing()
        settle()
    }

    // Every button of the page is large enough for a finger.
    @Test fun touchTargets() = app {
        overview()
        scrollTo("Road report")
        click("Road report")
        val density = activity.resources.displayMetrics.density
        val buttons = heardNodes().filter { SemanticsActions.OnClick in it.config }
        assertTrue(buttons.size > 12)
        for (node in buttons) {
            val words = node.name ?: node.config.getOrNull(SemanticsProperties.Text)
            assertTrue("$words is ${node.size.height / density} dp high", node.size.height / density > 47.9f)
        }
    }

    // Free build is in Settings, for a town of the player's own.

    @Test fun freeBuild() = picture("settings-free-build") {
        play("day-12")
        showSettings(model)
        scrollTo("Free build")
        find("This town")
        click("Free build")
        assertEquals(true, session.status?.freeBuild)
        showOverview(model.progress, model.sheets)
        waitFor("Statistics")
        assertNull(words { it == "Free build" || it == "City finances" })
        showSettings(model)
        scrollTo("Free roads and buses, but no daily pay.")
    }

    @Test
    @Config(fontScale = 2f)
    fun freeBuildLarge() = picture("settings-free-build-largest-font") {
        showSettings(model)
        scrollTo("Free roads and buses, but no daily pay.")
    }

    @Test fun noFreeBuildInSandbox() = app {
        session.load(Source.Sandbox)
        settle()
        showSettings(model)
        waitFor("Sound & haptics")
        assertNull(words { it == "This town" || it == "Free build" })
    }
}
