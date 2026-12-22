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
import com.playroadwright.progression.takeGoalStep
import com.playroadwright.settings.showSettings
import java.time.Duration
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.GuideStep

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

    // A page opens from the end of the overview. Back finds the player where
    // they were, also when the town takes its time to answer.
    private fun backKeepsThePlace(link: String, button: String = "Done") = app {
        overview()
        fun scrolled() = heardNodes().firstNotNullOf {
            it.config.getOrNull(SemanticsProperties.VerticalScrollAxisRange)
        }.value()
        scrollTo(link)
        // Let the page come to rest.
        Picture.frames(Duration.ofSeconds(1))
        val before = scrolled()
        assertTrue("The page did not scroll", before > 0)
        click(link)
        Picture.run("the page to open") { model.sheets.title.endsWith(link, ignoreCase = true) && words { it == "Jobs filled" } == null }
        // The reading waits for these steps, while frames pass.
        session.step(600)
        find(button).second.config[SemanticsActions.OnClick].action!!()
        Picture.frames(Duration.ofMillis(300))
        waitFor(link)
        assertEquals(before, scrolled())
    }

    @Test fun backFromFinances() = backKeepsThePlace("City finances", "Back")
    @Test fun backFromStatistics() = backKeepsThePlace("Statistics")
    @Test fun backFromLand() = backKeepsThePlace("Map tiles")

    // The queue that made Review traffic open the overview is the one it
    // shows, though the town moved on in between.
    @Test fun reviewTraffic() = app {
        rush()
        val first = session.status!!.clock.substringAfter(", ")
        MainScope().launch {
            takeGoalStep(model.progress, model.sheets, GuideStep.ReviewTraffic, session.map!!, compact = false)
            session.step(600)
        }
        waitForStart("At ")
        waitFor("Jobs filled")
        assertFalse(session.status!!.clock.endsWith(first))
        assertNotNull(words { it.startsWith("At $first, ") })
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

    // Every button of the page and of the banners that lead to it is large
    // enough for a finger.
    private fun Picture.largeEnough(buttons: List<SemanticsNode>) {
        val density = activity.resources.displayMetrics.density
        for (node in buttons) {
            val words = node.name ?: node.config.getOrNull(SemanticsProperties.Text)
            assertTrue("$words is ${node.size.height / density} dp high", node.size.height / density > 47.9f)
        }
    }

    private fun Picture.buttons() = heardNodes().filter { SemanticsActions.OnClick in it.config }

    @Test fun touchTargets() = app {
        overview()
        scrollTo("Road report")
        click("Road report")
        assertTrue(buttons().size > 12)
        largeEnough(buttons())
    }

    @Test fun bannerTargets() = app {
        fun named(vararg names: String) = buttons().filter {
            it.config[SemanticsActions.OnClick].label in names || it.name in names
        }
        play("day-12")
        step(1801)
        val day = named("Dismiss day results", "Show road report")
        assertEquals(3, day.size)
        largeEnough(day)
        model.progress.daily = null
        model.progress.commutes = CommuteFeedback.Showing(CommuteSample(count = 4u, before = 42f, after = 31f, faster = 3u))
        settle()
        val commute = named("Dismiss commute comparison", "Show commute details in Town overview")
        assertEquals(2, commute.size)
        largeEnough(commute)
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
