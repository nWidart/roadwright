package com.playroadwright

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.transit.Transit.Page
import com.playroadwright.game.transit.Transit.Request
import com.playroadwright.game.transit.buses
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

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
        repeat(4) {
            if (find("Return").second.boundsInRoot.isEmpty) drag(200f, 820f, 200f, 520f, steps = 60)
        }
        click("Return")
        assertEquals(3, tool.transit.draft?.periods?.size)
        assertEquals(Page.Service, tool.transit.page)
    }

    // The periods in the review.
    @Test fun periods() = picture("transport-periods") {
        draw()
        click("Review")
        tool.schedule(tool.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(16, 1), listOf(20, 0))))
        settle()
        drag(200f, 820f, 200f, 640f, steps = 40)
    }

    // A line that has run for a few hours, and its page.
    @Test fun line() = picture("transport-line") {
        run()
        session.buses(Request.Inspect(Page.Line(1u)))
        settle()
    }

    // A stop of the running line, with the next buses and who waits.
    @Test fun stop() = picture("transport-stop") {
        run()
        session.buses(Request.Inspect(Page.Stop(tool.transit.stops[0].id)))
        settle()
        assertTrue(tool.transit.page is Page.Stop)
    }

    // Place a stop on its own.
    @Test fun place() = picture("transport-place") {
        click("Transport")
        click("Place a stop")
        assertTrue(tool.transit.placing && session.drawing)
    }

    private val Picture.tool: BusTool get() = session.tool as BusTool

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
        session.buses(Request.Change(tool.transit.draft!!.service))
        settle()
        assertNotNull(tool.transit.focus)
        step(300)
        session.buses()
        settle()
    }
}
