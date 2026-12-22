package com.playroadwright.game.inspection

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.grown
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.letters.guidance
import com.playroadwright.game.letters.pickedLetter
import com.playroadwright.game.letters.pin
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.letters.selectedLetter
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.settle
import com.playroadwright.game.towns.Camera
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.roadwright_native.InspectionRequest

// The words and the people on the card of a building in a made-up town,
// and the freight route behind a noise letter.
class BuildingCardCheck {
    private suspend fun Checking.town(): Pair<Session, Inspection> {
        val session = session(store("towns"))
        val inspection = Inspection(session)
        session.load(Source.Import(grown("day-12")))
        session.settle()
        return session to inspection
    }

    // The card of the first building of a model that `test` likes.
    private suspend fun Inspection.building(model: Float, test: (InspectionDetail) -> Boolean = { true }): InspectionDetail {
        val rows = session.map!!.snapshot.buildings.chunked(6).filter { it[3] == model }
        for (row in rows) {
            inspect(InspectionRequest.Map(row[0], row[1], 1f))
            session.settle()
            inspector.detail?.takeIf(test)?.let { return it }
        }
        error("No such building")
    }

    @Test
    fun `rows keep their place and new people come last`() {
        val first = PeopleOrder().next("shop", listOf("a", "b", "c"))
        assertEquals(listOf("a", "b", "c"), first.ids)
        assertEquals(listOf("a", "c", "d"), first.next("shop", listOf("d", "c", "a")).ids)
        assertEquals(listOf("c", "a"), first.next("home", listOf("c", "a")).ids)
    }

    @Test
    fun `a shop says who is on site and how many fit`() = checking {
        val (_, inspection) = town()
        val detail = inspection.building(3f)
        val notes = detail.frame.building!!
        assertEquals(notes.summary, detail.summary)
        assertTrue("jobs filled" in notes.summary && notes.summary.endsWith("on site"))
        assertEquals(3, notes.capacity.size)
        assertTrue(notes.reason.isNotEmpty() && notes.verdict.isNotEmpty())
        assertEquals(notes.people.size, inspection.people(detail).size)
    }

    @Test
    fun `a farm says what it gives off now`() = checking {
        val (_, inspection) = town()
        val farm = inspection.building(FARM)
        assertTrue(farm.frame.building!!.emissions.startsWith("Emissions now · "))
        assertEquals("", inspection.building(0f).frame.building!!.emissions)
    }

    // The order stays while the clock runs, and on the way back from one of
    // the people, also once Rust ranks them another way.
    @Test
    fun `the workers of a shop stay in their rows`() = checking {
        val (session, inspection) = town()
        val shop = inspection.building(3f) { it.building!!.people.size > 2 }
        fun ranked() = inspection.inspector.detail!!.frame.building!!.people.map { it.id }
        val rows = inspection.people(shop).map { it.person.id }
        assertEquals(ranked(), rows)
        for (hour in 1..24) {
            inspection.inspectPerson(rows.last())
            session.settle()
            session.step(steps = 150)
            session.settle()
            inspection.backToBuilding()
            session.settle()
            assertEquals(rows, inspection.people(inspection.inspector.detail!!).map { it.person.id })
            if (ranked() != rows) return@checking
        }
        error("Rust never ranked them another way")
    }

    @Test
    fun `a home with workers has a bus reach`() = checking {
        val (session, inspection) = town()
        val home = inspection.building(0f) { it.building!!.people.isNotEmpty() }
        // It waits for its turn behind what is queued.
        val gate = CompletableDeferred<Unit>()
        session.enqueueAside { gate.await() }
        val answer = async { inspection.busReach(home.building!!) }
        assertNull(withTimeoutOrNull(200.milliseconds) { answer.join() })
        gate.complete(Unit)
        val reach = answer.await()
        assertNotNull(reach)
        assertTrue(reach.access.startsWith("No link ") && reach.commuting.endsWith("on bus"))
    }

    @Test
    fun `a noise letter shows its freight route and comes back`() = checking {
        val (session, inspection) = town()
        // A letter about a drive tells the rule of a numbered town.
        val drive = inspection.letters.open.first { it.needed > 0u }
        assertTrue("reliable trips to work" in drive.progress)
        assertEquals(drive.pinNote, drive.guidance)
        inspection.toggleRoute()
        assertFalse(inspection.inspector.routeOnly)

        val letter = inspection.letters.open.first { "noise" in it.said }
        // The writer opened from a home or a car keeps the usual way to work.
        inspection.inspect(InspectionRequest.Entity(letter.writer))
        session.settle()
        inspection.inspector.run {
            assertTrue(detail!!.frame.noiseRoute.size >= 4 && detail.frame.usual.size >= 4)
            assertTrue(freight.isEmpty())
        }
        assertTrue(inspection.selectedLetter == letter && inspection.pickedLetter == null)
        inspection.toggleRoute()
        assertFalse(inspection.inspector.routeOnly)

        inspection.readMark(LetterMark.Envelope(letter))
        session.settle()
        val route = inspection.inspector.freight
        assertTrue(route.size >= 4 && inspection.inspector.expanded)
        // The card opened for the letter. Opened for its writer, it is about
        // both.
        assertEquals(letter, inspection.pickedLetter)
        // The card moves off the pin, not off the writer.
        val view = Camera(letter.pin.x, letter.pin.y - 100, 1.0)
        val covering = Bounds(8.0, 400.0, 352.0, 720.0)
        assertEquals(letter.pin.y + 24, inspection.revealing(view, Point(180.0, 400.0), covering).y)
        inspection.toggleFollowing()
        inspection.toggleRoute()
        inspection.inspector.run { assertTrue(routeOnly && !expanded && !following) }

        // The whole route fits above the card.
        val center = Point(180.0, 400.0)
        val sheet = Bounds(8.0, 640.0, 352.0, 720.0)
        val camera = inspection.revealing(session.camera!!, center, sheet)
        for (i in route.indices step 2) {
            val x = center.x + (route[i] - camera.x) * camera.zoom
            val y = center.y + (route[i + 1] - camera.y) * camera.zoom
            assertTrue(x in 0.0..360.0 && y in 100.0..640.0, "$x, $y")
        }
        // It fits again as the card folds, but not after a pan.
        val smaller = sheet.inset(0.0, 10.0)
        assertTrue(inspection.revealing(camera, center, smaller) != camera)
        val panned = Camera(0.0, 0.0, 1.0)
        assertEquals(panned, inspection.revealing(panned, center, sheet))

        inspection.toggleRoute()
        inspection.inspector.run { assertTrue(!routeOnly && expanded) }
        // Without freight to show the letter comes back by itself.
        inspection.toggleRoute()
        val home = inspection.inspector
        inspection.building(0f)
        val bare = home.received(inspection.inspector.detail, home.request!!)
        assertTrue(!bare.routeOnly && bare.expanded)
        assertNull(inspection.inspector.letterWriter)
    }

    private companion object {
        const val FARM = 9f
    }
}
