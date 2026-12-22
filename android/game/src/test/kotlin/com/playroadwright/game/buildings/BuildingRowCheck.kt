package com.playroadwright.game.buildings

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.river
import com.playroadwright.game.settle
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred

// A finger that slides along a road puts up a row. One that rests first
// aims a single building. As in the iOS BuildingRowCheck.
class BuildingRowCheck {
    private class Site(val session: Session, val tool: BuildingTool, from: Point, private val dx: Double, private val dy: Double) {
        private val start = from
        val lots get() = session.map!!.lots.size

        // A place beside the street, `along` metres from its start.
        fun beside(along: Double) = Point(start.x + dx * along + dy * 14, start.y + dy * along - dx * 14)

        // Slide along the street, from here to there.
        fun slide(from: Double, to: Double, lift: Boolean = true) {
            var stroke = Stroke(beside(from), 1.0)
            session.touch(stroke, ended = false)
            var along = from + 8
            while (along <= to) {
                stroke = stroke.moved(beside(along))
                session.touch(stroke, ended = false)
                along += 12
            }
            if (lift) session.touch(stroke, ended = true)
        }
    }

    // The sandbox starts with one street and has every building.
    private suspend fun Checking.sandbox(name: String): Site {
        val session = session(store(name))
        session.load(Source.Import(river))
        session.settle()
        session.load(Source.Sandbox)
        session.settle()
        return session.placing()
    }

    private fun Session.placing(): Site {
        val session = this
        val home = session.deck.choices.first { it.kind == 0u && it.available }.model
        val street = session.map!!.roads.maxBy { it.bounds.width + it.bounds.height }.line
        val from = Point(street[0].toDouble(), street[1].toDouble())
        val dx = street[street.size - 2] - from.x
        val dy = street[street.size - 1] - from.y
        val length = hypot(dx, dy)
        assertTrue(length > 200, "The street is $length m")
        session.buildings(BuildingTool.Mode.Place(home))
        return Site(session, session.tool as BuildingTool, from, dx / length, dy / length)
    }

    @Test
    fun `a slide puts up a row and one undo takes it away`() = checking {
        val site = sandbox("Row")
        val session = site.session
        val before = site.lots
        site.slide(20.0, 150.0, lift = false)
        session.settle()
        val up = site.lots - before
        assertTrue(up > 1, "$up went up")
        assertNull(site.tool.site)
        assertTrue(site.tool.hint.text.endsWith(" · $up put up"), site.tool.hint.text)
        site.slide(20.0, 150.0)
        session.settle()
        assertNull(site.tool.row)
        assertEquals(before + up, site.lots)
        assertEquals("$up buildings built", site.tool.hint.text)
        assertEquals(1, session.notes.size)

        session.undo()
        session.settle()
        assertEquals(before, site.lots)
        assertTrue("built" !in site.tool.hint.text)
        session.redo()
        session.settle()
        assertEquals(before + up, site.lots)
    }

    @Test
    fun `a finger that rests aims one`() = checking {
        val site = sandbox("Aim")
        val session = site.session
        val before = site.lots
        val aim = Stroke(site.beside(20.0), 1.0).placingPin()
        session.touch(aim, ended = false)
        session.touch(aim.moved(site.beside(80.0)), ended = false)
        session.settle()
        assertNull(site.tool.row)
        assertEquals(before, site.lots)
        val shown = assertNotNull(site.tool.site)
        assertTrue(shown.allowed && shown.placing!!.chips.size > 1)
        session.touch(aim.moved(site.beside(80.0)), ended = true)
        session.settle()
        assertEquals(before + 1, site.lots)

        // A quick tap still puts up one, where it came down.
        session.touch(Stroke(site.beside(130.0), 1.0), ended = true)
        session.settle()
        assertEquals(before + 2, site.lots)
        assertNull(site.tool.built)
    }

    @Test
    fun `a second finger ends the row and keeps it`() = checking {
        val site = sandbox("Pinch")
        val session = site.session
        val before = site.lots
        site.slide(20.0, 150.0, lift = false)
        session.cancelTouch(navigating = true)
        session.settle()
        assertTrue(site.lots > before + 1)
        assertNull(site.tool.row)
        assertEquals(1, session.notes.size)
    }

    @Test
    fun `a row is saved when it ends`() = checking {
        val session = session(store("Saved"))
        session.load(Source.Import(river))
        session.settle()
        session.copyWithUnlimitedBuildings()
        session.settle()
        val site = session.placing()
        val before = site.lots
        val saves = session.saves
        site.slide(20.0, 190.0, lift = false)
        session.settle()
        assertTrue(site.lots > before)
        assertEquals(saves, session.saves)
        session.cancelTouch()
        session.settle()
        assertEquals(saves + 1, session.saves)
    }

    // The town is slow, so both slides are over before the first building
    // goes up. Each keeps its own places, and its own step of undo.
    @Test
    fun `two quick rows stay apart`() = checking {
        val site = sandbox("Quick")
        val session = site.session
        val before = site.lots
        val gate = CompletableDeferred<Unit>()
        session.enqueue { gate.await() }
        site.slide(20.0, 90.0)
        site.slide(140.0, 240.0)
        assertEquals(before, site.lots)
        gate.complete(Unit)
        session.settle()
        val lots = session.map!!.lots.map { it.plot }
        assertEquals(2, session.notes.size)
        session.undo()
        session.settle()
        val first = session.map!!.lots.map { it.plot }
        val second = lots.filter { old -> first.none { it.x == old.x && it.y == old.y } }
        assertTrue(second.size > 1 && first.size > before + 1, "${first.size - before} and ${second.size}")
        val far = site.beside(120.0)
        val near = site.beside(0.0)
        assertTrue(second.all { hypot(it.x - near.x, it.y - near.y) > hypot(far.x - near.x, far.y - near.y) })
        session.undo()
        session.settle()
        assertEquals(before, site.lots)
    }
}
