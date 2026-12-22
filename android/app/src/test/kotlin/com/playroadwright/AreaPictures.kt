package com.playroadwright

import android.view.View
import android.view.ViewGroup
import com.playroadwright.areas.AreaNamesView
import com.playroadwright.game.areas.AreaDraft
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.areas.townPins
import com.playroadwright.game.map.Point
import com.playroadwright.game.towns.Camera
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

// Towns & districts: the planner over the map, a draft, the name and
// market sheet, the report and the names on the play map.
class AreaPictures : Pictures() {
    private val Picture.planner: AreaPlanner get() = session.tool as AreaPlanner

    private fun Picture.openPlanner() {
        click("Menu")
        click("Towns & districts")
        assertNotNull(planner.report)
    }

    // Paint a town with the box brush, as a finger would.
    private fun Picture.paintTown() {
        click("New town")
        click("Brush size")
        click("Box")
        drag(80f, 260f, 300f, 520f)
        assertTrue(planner.draft!!.area.cells.isNotEmpty())
    }

    // A town around every building of the level 25 playtest.
    private fun Picture.millbrook() {
        open(playtest("level-25"))
        openPlanner()
        val report = planner.report!!
        val draft = AreaDraft(report, parent = 0)
        draft.brush = AreaDraft.Brush.BOX
        draft.begin(Point(report.plots.minOf { it.pos.x }, report.plots.minOf { it.pos.y }))
        draft.move(Point(report.plots.maxOf { it.pos.x }, report.plots.maxOf { it.pos.y }))
        draft.finish()
        draft.area = draft.area.copy(name = "Millbrook")
        planner.draft = draft
        planner.apply()
        settle()
        assertEquals("Millbrook", planner.selection?.name)
    }

    @Test fun empty() = picture("areas-empty") {
        session.playing = true
        openPlanner()
        assertFalse(session.playing)
    }

    // Raised roads and signs, close by in the planner.
    @Test fun junction() = picture("areas-junction") {
        open(playtest("level-100"))
        openPlanner()
        planner.camera = Camera(-795.0, -1185.0, 1.2)
    }

    // The planner shows the pictures of the map, and paints only what it
    // comes closer to. To lay out and draw the town again would hold up
    // its first frame and every pan.
    @Test fun sharesTheMap() = app {
        open(playtest("level-100"))
        session.camera = Camera(-795.0, -1185.0, 0.2)
        settle()
        openPlanner()
        val (play, plan) = overviews
        assertEquals(0, plan.painted)
        assertEquals(play.pictureBytes().first, plan.pictureBytes().first)
        planner.camera = Camera(-795.0, -1185.0, 1.2)
        settle()
        assertEquals(1, plan.painted)
        repeat(10) {
            planner.camera = planner.camera!!.copy(x = -795.0 + it)
            settle()
        }
        assertEquals(1, plan.painted)
        assertTrue(plan.showing().sharp)
        // The play map keeps its own sharp pictures meanwhile, so one more
        // is enough here. A picture takes up to 36 million bytes.
        planner.camera = Camera(37.0, 109.0, 1.2)
        settle()
        assertEquals(2, plan.painted)
        assertTrue(plan.pictureBytes().second in 1..<40_000_000)
        // A closed one must not wait for the garbage collector.
        click("Done")
        assertEquals(0L, plan.pictureBytes().second)
    }

    @Test fun draft() = picture("areas-draft") {
        openPlanner()
        paintTown()
    }

    @Test fun nameAndMarket() = picture("areas-name-market") {
        openPlanner()
        paintTown()
        click("Name & market")
    }

    @Test fun saved() = picture("areas-saved") {
        openPlanner()
        paintTown()
        click("Save")
        assertNull(planner.draft)
        assertEquals("Town 1", planner.selection?.name)
    }

    @Test fun district() = picture("areas-district") {
        openPlanner()
        paintTown()
        click("Save")
        click("New district")
        drag(150f, 350f, 230f, 420f)
    }

    @Test fun report() = picture("areas-report") {
        millbrook()
        click("Regional report, markets and area statistics")
    }

    // A made-up town, half of it named West, as a day of drives to work goes by.
    private fun Picture.west() {
        play("day-12")
        openPlanner()
        val draft = AreaDraft(planner.report!!, parent = 0)
        draft.brush = AreaDraft.Brush.BOX
        draft.begin(Point(-600.0, -600.0))
        draft.move(Point(50.0, 600.0))
        draft.finish()
        draft.area = draft.area.copy(name = "West")
        planner.draft = draft
        planner.apply()
        settle()
        click("Done")
        step(1200)
        openPlanner()
        click("Regional report, markets and area statistics")
        waitFor("Show blue ring")
    }

    @Test fun crossing() = picture("areas-crossing") { west() }

    @Test
    @Config(fontScale = 2f)
    fun crossingLarge() = picture("areas-crossing-largest-font") {
        west()
        scrollTo { it.startsWith("Shop visits by bus") }
    }

    // The place for a second town, from the plan in the report.
    @Test fun ring() = picture("areas-ring") {
        west()
        click("Show blue ring")
        assertNull(model.sheets.shown)
        assertEquals(planner.report!!.focus!!.x, planner.camera!!.x, 0.0)
    }

    // The pictures leave out the menu, a window of its own. Choosing from
    // it frames the area.
    @Test fun picker() = app {
        millbrook()
        planner.camera = null
        click("Choose an area")
        click("Millbrook")
        assertEquals(planner.selected, planner.report!!.areas.single().id)
        assertNotNull(planner.camera)
    }

    // Leaving the planner shows the town's name on the play map, and Undo
    // takes the plan back.
    @Test fun playMap() = picture("areas-play-map") {
        millbrook()
        click("Done")
        assertNull(session.tool)
        assertTrue(session.canUndo)
        val pin = session.map!!.townPins.single()
        session.camera = Camera(pin.x, pin.y, 0.35)
    }

    // The names lie under the traffic, as iOS draws them with the map, and
    // draw again only when the map or the camera moves, not with each step
    // of traffic.
    @Test fun namesStayUnderTheTraffic() = app {
        millbrook()
        click("Done")
        val views = activity.window.decorView.areaViews()
        val names = views.filterIsInstance<AreaNamesView>().single()
        val layers = names.parent as ViewGroup
        val traffic = views.filterIsInstance<TrafficView>().single()
        assertTrue(layers.indexOfChild(names) < layers.indexOfChild(traffic))
        val pin = session.map!!.townPins.single()
        session.camera = Camera(pin.x, pin.y, 0.35)
        settle()
        shadowOf(names).clearWasInvalidated()
        step(50)
        assertFalse(shadowOf(names).wasInvalidated())
        session.camera = Camera(pin.x, pin.y, 0.7)
        settle()
        assertTrue(shadowOf(names).wasInvalidated())
    }

    @Test
    @Config(qualifiers = "+land")
    fun landscape() = picture("areas-landscape") {
        openPlanner()
        click("New town")
        drag(300f, 150f, 420f, 220f)
    }

    // Back drops the draft, then leaves the planner.
    @Test fun back() = app {
        openPlanner()
        click("New town")
        activity.onBackPressedDispatcher.onBackPressed()
        settle()
        assertNull(planner.draft)
        activity.onBackPressedDispatcher.onBackPressed()
        settle()
        assertNull(session.tool)
    }
}

private fun View.areaViews(): Sequence<View> = sequence {
    yield(this@areaViews)
    if (this@areaViews is ViewGroup) for (i in 0 until childCount) yieldAll(getChildAt(i).areaViews())
}
