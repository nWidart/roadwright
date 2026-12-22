package com.playroadwright

import com.playroadwright.game.Source
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.streetSketch
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.StartMap
import com.playroadwright.progression.showGoals
import com.playroadwright.progression.showOverview
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.CommuteSample

// The goals and the money of a made-up town: the guided card, the street
// to copy, the window of a new level, the day card, the road report and
// the accounts. Each also at the largest font, and on its side where the
// room is short.
class GoalPictures : Pictures() {
    private fun Picture.play(town: String) {
        open(grown(town))
        session.playing = false
        settle()
    }

    private fun Picture.fresh() {
        session.load(Source.New(StartMap.Seed(0u), "Fresh"))
        settle()
        session.playing = false
        waitFor("Draw a two-way street near farmland")
    }

    private fun Picture.waitForStart(words: String) = waitFor("$words …") { it.startsWith(words) }

    private fun Picture.scrollTo(match: (String) -> Boolean) {
        val screen = activity.resources.configuration
        val x = screen.screenWidthDp / 2f
        repeat(15) {
            if (words(match)?.let { !find(it).second.boundsInRoot.isEmpty } == true) return
            drag(x, screen.screenHeightDp * 0.75f, x, screen.screenHeightDp * 0.4f, steps = 30)
        }
        error("Those words never came into sight")
    }

    private fun Picture.scrollTo(label: String) = scrollTo { it == label }

    // The guided card on the map.

    @Test fun start() = picture("goal-guide-start") { fresh() }

    @Test
    @Config(fontScale = 2f)
    fun startLarge() = picture("goal-guide-start-largest-font") { fresh() }

    @Test
    @Config(qualifiers = "+land")
    fun startLandscape() = picture("goal-guide-start-landscape") { fresh() }

    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun startLandscapeLarge() = picture("goal-guide-start-landscape-largest-font") { fresh() }

    private fun Picture.sketch() {
        fresh()
        click("Preview a street")
        waitForStart("350 m · $")
        assertNotNull(session.streetSketch.street)
        assertTrue(session.tool is StreetTool)
    }

    @Test fun sketch() = picture("goal-guide-sketch") { sketch() }

    @Test
    @Config(fontScale = 2f)
    fun sketchLarge() = picture("goal-guide-sketch-largest-font") { sketch() }

    @Test
    @Config(qualifiers = "+land")
    fun sketchLandscape() = picture("goal-guide-sketch-landscape") { sketch() }

    @Test fun trip() = picture("goal-guide-trip") {
        play("level-2")
        waitFor("Follow worker")
    }

    @Test fun follow() = picture("goal-guide-follow") {
        play("level-2")
        waitFor("Follow worker")
        click("Follow worker")
        assertTrue(model.inspection.inspector.following)
    }

    @Test fun folded() = picture("goal-guide-folded") {
        play("level-2")
        waitFor("Follow worker")
        click("Fold the next step")
        find("Show the next step")
    }

    // Undo in a paused town moves no clock. The guide reads the town again,
    // and its buttons work at once.
    @Test fun undo() = app {
        play("level-2")
        waitFor("Follow worker")
        session.street()
        val road = session.map!!.roads.first().line
        session.touch(Stroke(Point(road[0].toDouble(), road[1].toDouble()), 1.0), ended = true)
        session.touch(Stroke(Point(road[0] - 60.0, road[1] + 60.0), 1.0), ended = true)
        settle()
        session.stopDrawing()
        assertTrue(session.canUndo)
        session.undo()
        settle()
        assertTrue(session.canRedo)
        waitFor("Follow worker")
        click("Follow worker")
        assertTrue(model.inspection.inspector.following)
    }

    @Test fun shops() = picture("goal-guide-shops") {
        play("level-3")
        waitForStart("Shops supplied")
    }

    @Test
    @Config(qualifiers = "+land", fontScale = 2f)
    fun shopsLandscapeLarge() = picture("goal-guide-shops-landscape-largest-font") {
        play("level-3")
        waitForStart("Shops supplied")
    }

    // The goals in full.

    private fun Picture.goals(town: String) {
        play(town)
        showGoals(model.progress, model.sheets)
        waitFor("Goals")
    }

    @Test fun goalsTrip() = picture("goal-list-trip") { goals("level-2") }

    @Test
    @Config(fontScale = 2f)
    fun goalsTripLarge() = picture("goal-list-trip-largest-font") { goals("level-2") }

    @Test
    @Config(qualifiers = "+land")
    fun goalsTripLandscape() = picture("goal-list-trip-landscape") { goals("level-2") }

    @Test fun goalsTraffic() = picture("goal-list-traffic") { goals("level-4") }

    @Test fun goalsShift() = picture("goal-list-shift-hint") {
        goals("day-12")
        waitFor("Steel mill …") { "missed two start deadlines" in it }
    }

    @Test
    @Config(fontScale = 2f)
    fun goalsShiftLarge() = picture("goal-list-shift-hint-largest-font") {
        goals("day-12")
        scrollTo { "missed two start deadlines" in it }
    }

    // The window of a level just reached.

    private fun Picture.levelUp(town: String = "level-4", steps: Int = 600) {
        play(town)
        step(steps)
        assertNotNull(model.progress.levelUp)
        find("Continue")
    }

    @Test fun level() = picture("goal-level-up") { levelUp() }

    // Level 2 offers its new roads. Later levels only name them.
    @Test fun levelTwo() = picture("goal-level-up-two") { levelUp("level-1", 2400) }

    @Test
    @Config(fontScale = 2f)
    fun levelLarge() = picture("goal-level-up-largest-font") { levelUp() }

    @Test
    @Config(qualifiers = "+land")
    fun levelLandscape() = picture("goal-level-up-landscape") { levelUp() }

    // The day card of a made-up town and the report it leads to.

    private fun Picture.dayCard() {
        play("day-12")
        step(1801)
        assertNotNull(model.progress.visibleDay)
    }

    @Test fun day() = picture("goal-day-card") { dayCard() }

    @Test
    @Config(fontScale = 2f)
    fun dayLarge() = picture("goal-day-card-largest-font") { dayCard() }

    @Test
    @Config(qualifiers = "+land")
    fun dayLandscape() = picture("goal-day-card-landscape") { dayCard() }

    // The commutes since a road edit, and the report they lead to.
    @Test fun comparison() = picture("goal-commute-banner") {
        dayCard()
        model.progress.daily = null
        model.progress.commutes = CommuteFeedback.Showing(CommuteSample(count = 4u, before = 42f, after = 31f, faster = 3u))
        settle()
        find("Dismiss commute comparison")
    }

    private fun Picture.roads() {
        dayCard()
        val note = model.progress.daily!!.report.note!!.text
        click(note)
        waitForStart("Last rush · ")
        assertNull(model.progress.daily)
    }

    @Test fun roadReport() = picture("goal-road-report") { roads() }

    @Test
    @Config(fontScale = 2f)
    fun roadReportLarge() = picture("goal-road-report-largest-font") { roads() }

    // The queue opens the lanes of its junction and closes the overview.
    @Test fun queue() = picture("goal-road-report-lanes") {
        roads()
        click(words { it.startsWith("Last rush · ") }!!)
        // The lanes show in a sheet of their own.
        Picture.run("the lanes to open") { words { it.startsWith("Last rush · ") } == null }
        settle()
        assertTrue(session.tool is JunctionTool)
        waitForStart("Choose a lane by where traffic comes from")
    }

    // Review traffic brings the traffic back into sight each time.
    @Test fun review() = app {
        play("day-12")
        showOverview(model.progress, model.sheets)
        waitForStart("City Level")
        fun trafficShows() = !find("Commutes and deliveries").second.boundsInRoot.isEmpty
        repeat(2) {
            scrollTo("Review traffic")
            click("Review traffic")
            Picture.run("the traffic to show again") { trafficShows() }
            settle()
        }
        // The queue under it opens the lanes of its junction.
        scrollTo("Junction lanes")
        click("Junction lanes")
        Picture.run("the junction to open") { session.tool is JunctionTool }
        settle()
        waitForStart("Choose a lane by where traffic comes from")
    }

    @Test fun overview() = picture("goal-overview") {
        dayCard()
        model.progress.daily = null
        showOverview(model.progress, model.sheets)
        waitForStart("City Level")
    }

    private fun Picture.accounts() {
        play("day-12")
        step(2 * 2400)
        model.progress.closeLevelUp()
        model.progress.daily = null
        showOverview(model.progress, model.sheets)
        waitFor("Town accounts")
        scrollTo("Town accounts")
        click("Town accounts")
        waitFor("History")
    }

    @Test fun accounts() = picture("goal-accounts") { accounts() }

    @Test fun statement() = picture("goal-accounts-day") {
        accounts()
        scrollTo("Operating result")
    }

    @Test
    @Config(fontScale = 2f)
    fun statementLarge() = picture("goal-accounts-day-largest-font") {
        accounts()
        scrollTo("Operating result")
    }

    @Test fun forecast() = picture("goal-accounts-forecast") {
        accounts()
        scrollTo("What changes the balance?")
        click("What changes the balance?")
        scrollTo { it.startsWith("A bus costs $60") }
    }
}
