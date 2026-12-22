package com.playroadwright

import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsConfiguration
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.BusEdit

// The bus tool: the manager, a line being drawn and reviewed, a running
// line, a stop's arrivals and a lone stop. The finger touches the map
// through the session, in metres, as the checks do.
class TransitPictures : Pictures() {
    // Transport opens the manager over the map. River crossing has no lines.
    @Test fun manager() = picture("transport-manager") {
        click("Transport")
        assertEquals(Page.Manager, tool.transit.page)
    }

    // Two stops beside the river, with the route and how far people walk.
    @Test fun draft() = picture("transport-draft") { draw() }

    @Test
    @Config(qualifiers = "+land")
    fun draftLandscape() = picture("transport-draft-landscape") { draw() }

    // Where people want to go, under the route while it takes shape.
    @Test fun draftDemand() = picture("transport-draft-demand") { drawOverDemand() }

    @Test
    @Config(qualifiers = "w320dp-h640dp-port-xhdpi", fontScale = 2f)
    fun draftDemandNarrow() = picture("transport-draft-demand-narrow") { drawOverDemand() }

    @Test
    @Config(qualifiers = "+land")
    fun draftDemandLandscape() = picture("transport-draft-demand-landscape") { drawOverDemand() }

    private fun Picture.drawOverDemand() {
        draw()
        click("Bus demand")
        assertEquals(MapLayer.DEMAND, model.progress.layers.shownLayer)
        assertTrue(tool.transit.draft != null)
    }

    // The statistics lead to how the first line did, day by day.
    @Test fun fromStatistics() = picture("transport-from-statistics") {
        network()
        session.stopDrawing()
        settle()
        click("Map layers")
        click("Statistics")
        waitFor("Average trip time")
        find("Bus performance").second.config[SemanticsActions.OnClick].action!!()
        settle()
        assertTrue(tool.transit.page is Page.Performance)
    }

    // Back asks before it throws the route away.
    @Test fun discard() = picture("transport-discard") {
        draw()
        session.back()
        assertTrue(tool.discarding)
    }

    // The review: the route, the service and what it costs.
    @Test fun review() = picture("transport-review") {
        draw()
        click("Review")
        assertEquals(Page.Service, tool.transit.page)
    }

    // The review at the largest font: each row's value goes below its
    // name when the two do not fit side by side, as on iOS.
    @Test
    @Config(fontScale = 2f)
    fun reviewLargest() = picture("transport-review-largest") {
        draw()
        click("Review")
        assertEquals(Page.Service, tool.transit.page)
    }

    // The menu beside a stop of the route.
    @Test fun stopMenu() = picture("transport-stop-menu") {
        draw()
        click("Review")
        click("Edit stop 1")
        find("Insert before")
    }

    // Three periods, and the timetable back. A quick drag in the sheet
    // flings it to its foot, so the periods are set here and slow drags
    // bring the timetable up before the tap.
    @Test fun schedule() = picture("transport-schedule") {
        draw()
        click("Review")
        tool.schedule(tool.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(16, 1), listOf(20, 0))))
        settle()
        // Slow drags, until the timetable shows.
        reach("To Stop 1")
        click("To Stop 1")
        assertEquals(3, tool.transit.draft?.periods?.size)
        assertEquals(Page.Service, tool.transit.page)
    }

    // The periods in the review.
    @Test fun periods() = picture("transport-periods") {
        draw()
        click("Review")
        tool.schedule(tool.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(16, 1), listOf(20, 0))))
        settle()
        reach("Each period runs until the next starts. Set 0 buses for no service.")
        // The clock starts at six, in the first period.
        val periods = rows("Daytime").filter { it.texts.firstOrNull() in listOf("Daytime", "Evening", "Night") }
        assertEquals(listOf("Runs now", null, null), periods.map { it.getOrNull(SemanticsProperties.StateDescription) })
    }

    // The same periods set by the gap. More buses than the route has use for
    // stand at the limit.
    @Test fun gap() = picture("transport-gap") {
        draw()
        click("Review")
        tool.schedule(tool.transit.draft!!.copy(periods = listOf(listOf(6, 6), listOf(16, 1), listOf(20, 0))))
        settle()
        reach("At limit")
        click("Gap")
        find("At limit")
    }

    // The hours that need a bus, and what one of them says.
    @Test fun demand() = picture("transport-demand") {
        network()
        tool.startLine(tool.transit.lines[0])
        tool.review()
        settle()
        tool.schedule(tool.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(10, 1), listOf(16, 4), listOf(20, 0))))
        settle()
        reach("Match demand")
        click("Match demand")
        click("Demand by hour")
        waitFor("12:00", { it.startsWith("12:00 · ") })
    }

    // A line that has run for a few hours, and its page.
    @Test fun line() = picture("transport-line") {
        run()
        show(Page.Line(1u))
    }

    @Test
    @Config(qualifiers = "+land")
    fun lineLandscape() = picture("transport-line-landscape") {
        run()
        show(Page.Line(1u))
    }

    // Pause and Delete ask first.
    @Test fun pause() = picture("transport-pause") {
        run()
        show(Page.Line(1u))
        reach("Pause line")
        click("Pause line")
        find("Confirm pause")
        assertTrue(!tool.transit.lines[0].paused)
    }

    // Three lines, the most waiting first.
    @Test fun lines() = picture("transport-lines") {
        network()
        click("Sort by waiting")
        val waiting = tool.transit.order.sorted(tool.transit.lines).map { it.waiting.sum() }
        assertEquals(waiting.sortedDescending(), waiting)
    }

    // How a line did.
    @Test fun performance() = picture("transport-performance") {
        performed()
    }

    @Test
    @Config(qualifiers = "+land")
    fun performanceLandscape() = picture("transport-performance-landscape") {
        performed()
        drag(400f, 330f, 400f, 120f, steps = 40)
    }

    // The last charts, and the stops with full buses or long waits.
    @Test fun pressure() = picture("transport-pressure") {
        open(playtest("level-10"))
        click("Transport")
        show(Page.Performance(1u))
        assertTrue(tool.transit.report!!.days.last().pressure.isNotEmpty())
        reach("How we count")
        find("Find stop")
    }

    // The first day of a line has nothing to compare with, so no chart
    // draws a bar.
    @Test fun firstDay() = picture("transport-first-day") {
        run()
        show(Page.Performance(1u))
        val report = tool.transit.report!!
        assertEquals(1, report.days.size)
        val figure = report.days[0].figures[0]
        find(figure.title)
        assertThrows(IllegalStateException::class.java) {
            find("${report.days[0].title}, ${figure.title}: ${figure.value}")
        }
    }

    // One line on the map, whole, without the others.
    @Test fun alone() = picture("transport-alone") {
        network()
        show(Page.Line(1u))
        tool.showAlone(true)
        click("Show on map")
        assertTrue(tool.transit.solo && tool.transit.page == null)
    }

    // A copy starts with a name and a colour of its own.
    @Test fun copy() = picture("transport-copy") {
        network()
        tool.copyLine(tool.transit.lines[0])
        settle()
        click("Review")
        assertEquals(0u, tool.transit.draft?.id)
    }

    // A stop of the running line, with the next buses and who waits.
    @Test fun stop() = picture("transport-stop") {
        run()
        show(Page.Stop(tool.transit.stops[0].id))
        assertTrue(tool.transit.page is Page.Stop)
    }

    // Who waits for which stop.
    @Test fun queue() = picture("transport-stop-queue") {
        open(playtest("level-10"))
        click("Transport")
        val queue = tool.transit.stops.firstNotNullOf { stop ->
            show(Page.Stop(stop.id))
            tool.transit.board!!.arrivals.firstNotNullOfOrNull { it.queue.firstOrNull() }
        }
        assertTrue(tool.transit.stops.any { queue.to == "To ${it.name}" })
        reach("Show on map")
        waitFor(queue.to)
        assertThrows(IllegalStateException::class.java) { find("To ${queue.to}") }
        // The number on the colour of a line says little, so TalkBack hears
        // its name, in the same breath as where the people go.
        val line = tool.transit.board!!.arrivals.first { queue in it.queue }.line
        val row = rows("Show on map").single { it.texts == listOf(queue.to, "${queue.waiting}") }
        assertEquals(listOf(tool.transit.line(line)!!.name), row.getOrNull(SemanticsProperties.ContentDescription))
    }

    // The clock on the page of a stop does what the main one does.
    @Test fun stopClock() = app {
        run()
        show(Page.Stop(tool.transit.stops[0].id))
        val size = generateSequence(find("Play").second) { it.parent }.first { SemanticsActions.OnClick in it.config }.size
        assertTrue(minOf(size.width, size.height) >= 48 * activity.resources.displayMetrics.density.toInt())
        click("Play")
        assertTrue(session.playing)
        // The town plays by the clock of the test, which stands still.
        session.playing = false
        step(1)
        assertFalse(session.saved)
        session.playing = true
        click("Pause")
        settle()
        assertTrue(!session.playing && session.saved)
    }

    // However the player leaves the review, the route stays open on the map,
    // under a bar that says so and offers to throw it away.
    @Test fun leaveSchedule() = app {
        run()
        val ways = listOf<() -> Unit>(
            { click("Back") },
            { activity.onBackPressedDispatcher.onBackPressed() },
            { tap(200f, 60f) },
            { model.sheets.close() })
        for (leave in ways) {
            show(Page.Line(1u))
            tool.startLine(tool.transit.lines[0])
            tool.review()
            settle()
            waitFor("Review route")
            leave()
            settle()
            assertTrue(tool.transit.page == null && tool.transit.draft?.id == 1u && session.drawing)
            find("Review")
            find("Cancel")
            tool.discard()
            settle()
            assertTrue(tool.transit.draft == null && !session.drawing)
        }
    }

    // A paused line gets its buses when it runs again, in the words of the
    // web's schedule.
    @Test fun pausedSchedule() = app {
        network()
        tool.startLine(tool.transit.line(3u))
        tool.review()
        settle()
        waitFor("Fleet assigned on resume")
        reach("Match demand appears once the day has periods.")
    }

    // The roads no longer join the stops, so there is no service to set.
    @Test fun broken() = picture("transport-broken") {
        val town = Town.open(UUID.randomUUID(), activity.assets.open("River.json").use { it.readBytes() })
        val stops = listOf(130f, 360f, 130f, 460f)
        assertEquals("", town.game.changeBus(BusEdit.Service(0u, stops, byteArrayOf(0, 1), 10u)).problem)
        val cut = town.game.roadRemoval(130f, 410f, 6f)!!
        assertTrue(town.game.removeRoad(cut.road, cut.revision))
        open(town.export())
        click("Transport")
        show(Page.Line(1u))
        assertTrue(tool.transit.about!!.problem.isNotEmpty())
        click("Schedule")
        assertNull(tool.transit.draft)
    }

    // Place a stop on its own.
    @Test fun place() = picture("transport-place") {
        click("Transport")
        click("Place a stop")
        assertTrue(tool.transit.placing && session.drawing)
    }

    private val Picture.tool: BusTool get() = session.tool as BusTool

    // What TalkBack stops on in the window that shows `label`.
    private fun Picture.rows(label: String) =
        (find(label).first as ViewRootForTest).semanticsOwner.getAllSemanticsNodes(mergingEnabled = true).map { it.config }

    private val SemanticsConfiguration.texts: List<String>
        get() = getOrNull(SemanticsProperties.Text).orEmpty().map { it.text }

    private fun Picture.show(page: Page) {
        session.buses(Request.Inspect(page))
        settle()
    }

    // Drag the sheet up slowly until `label` shows. A quick drag flings it.
    private fun Picture.reach(label: String) {
        repeat(16) {
            if (runCatching { find(label) }.getOrNull()?.second?.boundsInRoot?.isEmpty == false) return
            drag(200f, 760f, 200f, 560f, steps = 60)
        }
        error("\"$label\" never came into sight")
    }

    // A town with a busy line and two copies of it, after a day and a half.
    // One of the copies is paused. The manager is open.
    private fun Picture.network() {
        val town = Town.open(UUID.randomUUID(), playtest("level-10"))
        town.game.setFreeBuild(true)
        open(town.export())
        click("Transport")
        for (name in listOf("Market line", "Night bus")) {
            tool.copyLine(tool.transit.lines[0])
            settle()
            tool.schedule(tool.transit.draft!!.copy(name = name, fleet = 2))
            session.buses(Request.Save)
            settle()
        }
        session.buses(Request.Change(BusEdit.Pause(3u, true)))
        settle()
        step(3600)
        session.buses()
        settle()
        assertEquals(3, tool.transit.lines.size)
    }

    private fun Picture.performed() {
        network()
        show(Page.Performance(1u))
        assertEquals(6, tool.transit.report?.days?.last()?.figures?.size)
    }

    private fun Picture.touch(point: Point) {
        session.touch(Stroke(point, session.camera!!.zoom), ended = true)
        settle()
    }

    private fun Picture.draw() {
        session.camera = Camera(160.0, 410.0, 1.6)
        click("Transport")
        tool.closePage()
        tool.startLine()
        settle()
        touch(Point(130.0, 360.0))
        touch(Point(130.0, 460.0))
        assertEquals(2, tool.transit.draft?.stops?.size)
    }

    // Start the line and let it run until the morning.
    private fun Picture.run() {
        draw()
        session.buses(Request.Save)
        settle()
        assertNotNull(tool.transit.focus)
        step(300)
        session.buses()
        settle()
    }
}
