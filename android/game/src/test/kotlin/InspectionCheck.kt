package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.yield
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.StreetShape

// Ports ios/InspectionCheck.swift. Its first cases, the idle tap, are in
// Inspection/IdleTapTest.kt. Its last cases, Move and Demolish from the
// card and the removal tool, belong to the building and road tools.
class InspectionCheck {
    @Test
    fun checkInspection() = checking {
        val store = store("Inspection")
        val town = store.add(river)
        val bridge = town.game.previewStreet(130f, 400f, 370f, 400f, 12f, StreetShape.Straight)!!
        assertTrue(town.game.buildStreet(bridge.id))
        // The first car has just reached the bridge. Earlier traffic is freight.
        town.game.advance(449u)
        store.save(town)
        val session = session(store)
        val inspection = Inspection(session)
        session.load(Source.Resume)
        session.settle()
        val camera = session.camera
        val home = Point(115.0, 305.0)
        val road = Point(250.0, 400.0)
        fun pick(point: Point) =
            inspection.inspect(InspectionRequest.Map(point.x.toFloat(), point.y.toFloat(), 16f))
        pick(road)
        session.settle()
        assertEquals("Road traffic", inspection.inspector.detail?.title)
        assertTrue(inspection.inspector.detail!!.frame.route.size >= 4)
        assertTrue(!inspection.inspector.following && session.camera == camera)

        pick(home)
        session.settle()
        val building = inspection.inspector.detail!!.building!!
        assertTrue(building.kind == "home" && building.needs.isNotEmpty())
        assertTrue(building.provisional)
        inspection.inspectPerson(building.people.first().id)
        session.settle()
        assertTrue(inspection.inspector.detail!!.frame.marks.size >= 6)
        inspection.backToBuilding()
        session.settle()
        assertEquals(building.id, inspection.inspector.detail?.building?.id)
        assertTrue(inspection.inspector.expanded && inspection.inspector.people)
        assertFalse(inspection.inspector.needsRefresh(445u, 449u))
        assertTrue(inspection.inspector.needsRefresh(449u, 451u))

        session.playing = true
        val status = session.status!!
        val positions = status.positions
        val i = (0 until positions.size step 5).first { positions[it + 4] == 0f }
        val car = Point(positions[i].toDouble(), positions[i + 1].toDouble())
        pick(car)
        session.settle()
        val driver = inspection.inspector.detail!!
        assertTrue(driver.frame.vehicle == (i / 5).toUInt() && driver.frame.route.size >= 4)
        assertEquals(Point(status.motion[i].toDouble(), status.motion[i + 1].toDouble()), driver.position(status, 0f))
        assertTrue(session.playing && session.camera == camera)
        inspection.toggleFollowing()
        assertTrue(inspection.inspector.following && session.camera!!.x == car.x)
        var wakes = 0
        session.play { deadline ->
            wakes += 1
            if (wakes == 2) session.playing = false
            deadline
        }
        val next = session.status!!
        val here = inspection.inspector.detail!!.position(next, 1f)!!
        assertTrue(next.tick == 450uL && session.camera!!.x == here.x && session.camera!!.y == here.y)
        assertTrue(inspection.inspector.detail!!.frame.route != driver.frame.route)
        assertEquals(car, inspection.inspector.detail!!.position(next, 0f))
        assertTrue(inspection.inspector.needsRefresh(450u, 451u))
        inspection.stopFollowing()
        assertTrue(!inspection.inspector.following && inspection.inspector.detail != null)
        pick(Point(0.0, 0.0))
        session.settle()
        assertNull(inspection.inspector.detail)

        pick(road)
        pick(home)
        session.settle()
        assertTrue(inspection.inspector.detail?.building?.id == building.id && !inspection.inspector.people)
        // iOS closes the card when the menu opens. The menu is not here yet.
        pick(road)
        inspection.dismiss()
        session.settle()
        assertNull(inspection.inspector.detail)
        pick(home)
        session.open(StreetTool(session))
        pick(road)
        session.settle()
        assertTrue(inspection.inspector.detail == null && session.start == null && session.error == null)
        session.stopDrawing()
        pick(road)
        session.settle()
        assertNotNull(inspection.inspector.detail)
        session.load(Source.Resume)
        session.settle()
        assertNull(inspection.inspector.detail)
    }

    // Android only: system Back goes from a resident back to their home,
    // then closes the card.
    @Test
    fun `system Back leaves a resident for the home, then closes`() = checking {
        val store = store("Back")
        val town = store.add(river)
        assertTrue(town.game.buildBridge())
        town.game.advance(449u)
        store.save(town)
        val session = session(store)
        val inspection = Inspection(session)
        session.load(Source.Resume)
        session.settle()
        assertFalse(inspection.back())
        inspection.inspect(InspectionRequest.Map(115f, 305f, 16f))
        session.settle()
        val building = inspection.inspector.detail!!.building!!
        inspection.inspectPerson(building.people.first().id)
        session.settle()
        assertTrue(inspection.back())
        session.settle()
        assertEquals(building.id, inspection.inspector.detail?.building?.id)
        assertTrue(inspection.back())
        assertFalse(inspection.showing)
    }

    // A card shows the same step as the status beside it. A watcher that
    // waits in `stepping` must still see the card of the status on screen.
    @Test
    fun `the card changes with the status it belongs to`() = checking {
        val (session, inspection) = bridged("Together")
        val first = followCar(session, inspection)
        var shown: InspectionDetail? = null
        val together = mutableListOf<Boolean>()
        session.watch(object : Session.Watcher {
            override suspend fun stepping(from: Status, to: Status) {
                yield()
                together += inspection.inspector.detail === shown && session.status === from
            }

            override fun shown(previous: Status?, status: Status) {
                shown = inspection.inspector.detail
            }
        })
        shown = inspection.inspector.detail
        repeat(3) { session.step(1) }
        session.settle()
        assertEquals(listOf(true, true, true), together)
        assertTrue(inspection.inspector.detail !== first && inspection.inspector.detail?.frame?.vehicle != null)
    }

    // Undo and Redo change the town under the card, so they close it.
    @Test
    fun `Undo and Redo close the card`() = checking {
        val store = store("Undo")
        store.add(river)
        val session = session(store)
        val inspection = Inspection(session)
        session.load(Source.Resume)
        session.settle()
        session.enqueue { session.commit { it.buildBridge() } }
        session.settle()
        assertTrue(session.canUndo && session.tool == null)
        val home = InspectionRequest.Map(115f, 305f, 16f)
        inspection.inspect(home)
        session.settle()
        assertTrue(inspection.showing)
        session.undo()
        session.settle()
        assertFalse(inspection.showing)
        inspection.inspect(home)
        session.settle()
        assertTrue(inspection.showing && session.canRedo)
        session.redo()
        session.settle()
        assertFalse(inspection.showing)
    }

    // A watcher that fails cannot keep a step from showing: Rust has
    // already taken it.
    @Test
    fun `a failing watcher still lets the step show`() = checking {
        val (session, _) = bridged("Failing")
        session.watch(object : Session.Watcher {
            override suspend fun stepping(from: Status, to: Status) = error("watcher failed")
        })
        val before = session.status!!.tick
        session.step(1)
        session.waitForInput()
        assertEquals(before + 1u, session.status!!.tick)
        assertEquals("watcher failed", session.error)
    }

    // River crossing with its bridge, 449 steps in, when the first car has
    // reached the bridge.
    private suspend fun Checking.bridged(name: String): Pair<Session, Inspection> {
        val store = store(name)
        val town = store.add(river)
        assertTrue(town.game.buildBridge())
        town.game.advance(449u)
        store.save(town)
        val session = session(store)
        val inspection = Inspection(session)
        session.load(Source.Resume)
        session.settle()
        return session to inspection
    }

    // Inspect the first car on the road and return its detail.
    private suspend fun followCar(session: Session, inspection: Inspection): InspectionDetail {
        val positions = session.status!!.positions
        val i = (0 until positions.size step 5).first { positions[it + 4] == 0f }
        inspection.inspect(InspectionRequest.Map(positions[i], positions[i + 1], 16f))
        session.settle()
        return inspection.inspector.detail!!.also { assertNotNull(it.frame.vehicle) }
    }
}
