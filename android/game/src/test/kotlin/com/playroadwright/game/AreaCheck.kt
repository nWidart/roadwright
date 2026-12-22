package com.playroadwright.game

import com.playroadwright.game.areas.AreaBorder
import com.playroadwright.game.areas.AreaDraft
import com.playroadwright.game.areas.AreaError
import com.playroadwright.game.areas.AreaLabels
import com.playroadwright.game.areas.AreaMarket
import com.playroadwright.game.areas.AreaReport
import com.playroadwright.game.areas.applyAreas
import com.playroadwright.game.areas.areaReport
import com.playroadwright.game.areas.planAreas
import com.playroadwright.game.areas.townPins
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/AreaCheck.swift. iOS opens the menu, where the planner lives;
// here the planner is a tool, and it opens before the first plan.
class AreaCheck {
    private val zero = Point(0.0, 0.0)

    @Test
    fun checkAreas() = checking {
        val store = store("Areas")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        val planner = session.planAreas()
        val report = session.areaReport()
        assertTrue(report.region.isEmpty() && report.areas.isEmpty() && report.plots.isNotEmpty())
        val town = AreaDraft(report, parent = 0)
        town.brush = AreaDraft.Brush.BOX
        town.begin(Point(51.0, 30.0))
        town.move(Point(-99.0, -25.0))
        town.move(Point(-1.0, 0.0))
        town.finish()
        assertTrue(town.area.cells.size == 8 && town.area.contains(Point(-1.0, 0.0)))
        assertTrue(!town.area.contains(Point(-26.0, 0.0)))
        val border = AreaBorder(town.area)
        assertEquals(Bounds.of(-25.0, 0.0, 100.0, 50.0), border.bounds)
        assertTrue(border.contains(Point(-12.0, 12.0)))
        // The outline stroked 2 m wide.
        assertTrue(!border.onEdge(Point(25.0, 12.0)) && border.onEdge(Point(75.0, 12.0)))
        val painted = town.area.cells
        town.begin(zero)
        town.move(Point(15000.0, 15000.0))
        town.finish()
        assertTrue(town.warning != null && town.area.cells == painted)
        town.area = town.area.copy(name = "  Île  ", market = AreaMarket.FOOD)
        val west = session.applyAreas(town.plan(report))
        assertTrue(session.saved && session.canUndo && session.map?.townPins?.firstOrNull()?.name == "Île")
        val district = AreaDraft(west, parent = 1)
        district.begin(Point(-300.0, 12.0))
        district.move(Point(300.0, 12.0))
        district.finish()
        assertEquals(town.area.cells, district.area.cells)
        district.undo()
        assertTrue(district.area.cells.isEmpty())
        district.brush = AreaDraft.Brush.BOX
        district.begin(zero)
        district.finish()
        district.area = district.area.copy(market = AreaMarket.TOOLS)
        val nested = session.applyAreas(district.plan(west))
        assertEquals(listOf(1L), nested.region.map { it.id })
        assertTrue(nested.hit(zero)?.id == 2L && session.map?.townPins?.size == 1)
        val sibling = AreaDraft(nested, parent = 1)
        sibling.brush = AreaDraft.Brush.BOX
        sibling.begin(zero)
        sibling.finish()
        assertTrue(sibling.area.cells.isEmpty() && !sibling.canUndo)
        val edit = AreaDraft(nested, parent = 0, existing = nested.areas[0])
        edit.mode = AreaDraft.Mode.ERASE
        edit.begin(zero)
        edit.finish()
        assertTrue(edit.area.cells.size == 1 && edit.area.contains(zero))
        edit.undo()
        edit.begin(zero)
        edit.finish(cancelled = true)
        assertTrue(edit.area.cells.size == 8 && !edit.canUndo)
        val east = AreaDraft(nested, parent = 0)
        east.begin(zero)
        east.finish()
        assertTrue(east.area.cells.intersect(edit.area.cells).isEmpty())
        east.area = east.area.copy(name = "île")
        val duplicate = assertFailsWith<AreaError>("Accepted a duplicate name") { session.applyAreas(east.plan(nested)) }
        assertTrue(duplicate.message!!.contains("already in use"))
        val old = assertFailsWith<AreaError>("Accepted an old plan") { session.applyAreas(town.plan(report)) }
        assertTrue(old.message!!.contains("changed"))
        val copy = assertNotNull(store.resume())
        output(".areas.json").writeBytes(copy.export())
        val removed = session.applyAreas(edit.plan(nested, removing = true))
        assertTrue(removed.areas.isEmpty() && session.map!!.townPins.isEmpty())
        session.undo()
        session.waitForInput()
        val restored = session.areaReport()
        assertTrue(restored.areas == nested.areas && session.map?.townPins?.size == 1)
        assertTrue(session.status?.tick == 0uL && session.camera == copy.camera)
        session.redo()
        session.waitForInput()
        assertTrue(session.map!!.townPins.isEmpty() && session.saved)
        assertNull(session.error)
        // The planner was open throughout, and kept the clock still.
        assertTrue(session.tool === planner && !session.playing)
        for (bounds in listOf(Bounds.of(0.0, 0.0, 320.0, 568.0), Bounds.of(0.0, 0.0, 640.0, 320.0))) {
            val p = Point(10.0, 100.0)
            val labels = AreaLabels(bounds, listOf(p))
            val first = assertNotNull(labels.place(p, 140.0))
            val second = assertNotNull(labels.place(p, 120.0))
            assertTrue(bounds.contains(first) && second.intersection(first) == null && !first.contains(p))
            assertNull(labels.place(p, 130.0))
        }
        checkMarketReport()
    }

    private fun checkMarketReport() {
        val data = """
        {"region":[], "areas":[
          {"id":1,"name":"West","parent":0,"market":1,"cells":[[0,0],[1,0]]},
          {"id":2,"name":"Port","parent":1,"market":2,"cells":[[0,0]]},
          {"id":3,"name":"East","parent":0,"market":3,"cells":[[2,0]]}],
         "plots":[
          {"pos":[5,1],"kind":"home","taken":4,"places":6,"noise":1,"air":0,"open":false},
          {"pos":[6,2],"kind":"shop","taken":2,"places":3,"noise":0,"air":0,"open":true},
          {"pos":[25,0],"kind":"shop","taken":1,"places":4,"noise":0,"air":0,"open":true}]}
        """
        val report = AreaReport.decode(data)
        val town = report.totals(report.areas[0])
        assertTrue(town.residents == 4 && town.exposed == 1 && town.homes == 1)
        assertTrue(town.jobs == 3 && town.places == 7 && town.shops == 2 && town.open == 1)
        assertEquals(1, report.totals(report.areas[1]).open)
        assertNull(report.focus)
        assertEquals("Tool market", report.areas[2].market.title)
    }

    // A made-up town counts arrivals and bus visits, and shows where a
    // second town could begin.
    @Test
    fun `the report of a made-up town has arrivals, bus visits and a ring`() = checking {
        val session = session(store("towns"))
        session.load(Source.Import(grown("day-12")))
        session.settle()
        val planner = session.planAreas()
        session.settle()
        val focus = assertNotNull(planner.report?.focus)
        assertTrue(planner.report!!.notes.isEmpty())
        planner.showRing()
        assertTrue(planner.camera?.x == focus.x && planner.camera?.y == focus.y)
        // The box around half of the town.
        val draft = AreaDraft(planner.report!!, parent = 0)
        draft.brush = AreaDraft.Brush.BOX
        draft.begin(Point(-600.0, -600.0))
        draft.move(Point(50.0, 600.0))
        draft.finish()
        planner.draft = draft
        assertNull(planner.ring)
        planner.apply()
        session.settle()
        // People drive to work, and the session counts them as they arrive.
        session.stopDrawing()
        session.step(2400)
        session.settle()
        val report = session.areaReport()
        val notes = report.notes.single { it.id.toLong() == report.areas.single().id }
        assertEquals(listOf("Jobs", "Arrivals", "Visits"), notes.borders.single().counts.map { it.label })
        assertEquals("Unassigned", notes.borders.single().name)
        assertTrue(notes.borders.single().counts.none { it.value == "0 in · 0 out" })
        assertTrue(notes.busVisits.startsWith("Shop visits by bus · 0 of "))
    }
}

// Whether a point lies on the outline stroked `width` metres wide with
// round caps, as Core Graphics strokes it in the Swift check.
private fun AreaBorder.onEdge(p: Point, width: Double = 2.0): Boolean {
    for (i in edge.indices step 4) {
        val ax = edge[i].toDouble()
        val ay = edge[i + 1].toDouble()
        val dx = edge[i + 2] - ax
        val dy = edge[i + 3] - ay
        val t = (((p.x - ax) * dx + (p.y - ay) * dy) / maxOf(1e-9, dx * dx + dy * dy)).coerceIn(0.0, 1.0)
        if (hypot(p.x - ax - t * dx, p.y - ay - t * dy) <= width / 2) return true
    }
    return false
}
