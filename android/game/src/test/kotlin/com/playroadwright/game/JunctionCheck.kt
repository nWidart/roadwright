package com.playroadwright.game

import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.junctions.JunctionControl
import com.playroadwright.game.junctions.JunctionSight
import com.playroadwright.game.junctions.showing
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.approaches
import com.playroadwright.game.junctions.direction
import com.playroadwright.game.junctions.entries
import com.playroadwright.game.junctions.exitOrder
import com.playroadwright.game.junctions.exits
import com.playroadwright.game.junctions.junctions
import com.playroadwright.game.junctions.reviewJunction
import com.playroadwright.game.junctions.serves
import com.playroadwright.game.junctions.trafficSummary
import com.playroadwright.game.junctions.turnShape
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.tools.Hint
import com.playroadwright.game.towns.Camera
import com.playroadwright.game.towns.Town
import java.util.UUID
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.JunctionEdit
import uniffi.roadwright_native.QueueAdvice

// Ports the junction part of ios/Check.swift, from `session.junctions()`
// on, so that Check.kt stays as it is. The Swift case of each step is in
// a comment. The tests after `main` check the rest of the panel, which
// the Swift checks leave to the simulator.
class JunctionCheck {
    // What the Swift check reads as `session.junction`. Here the junction
    // tool holds its own selection.
    private val Session.junction: JunctionTool? get() = tool as? JunctionTool

    private fun Session.tap(p: Point) = touch(Stroke(p, 1.05), ended = true)

    private val left = Point(137.0, 400.0)
    private val right = Point(370.0, 400.0)
    // The west end of the bridge, where it meets the river road.
    private val point = Point(130.0, 400.0)

    // River crossing with the bridge tapped out with the street tool, as
    // the Swift check has it when it opens the junctions.
    private suspend fun Checking.bridged(name: String): Session {
        val session = session(store(name))
        session.load(Source.Import(river))
        session.settle()
        session.street()
        session.tap(left)
        session.tap(right)
        session.settle()
        assertTrue(session.status?.budget == 2760 && session.canUndo)
        return session
    }

    // The map brings the junction out from under its panel when that leaves
    // room: above it, or beside it on a wide screen.
    @Test
    fun `the picked junction shows clear of its panel`() = checking {
        val session = bridged("Sight")
        session.stopDrawing()
        session.junctions()
        val tool = session.junction!!
        val upright = Bounds(0.0, 250.0, 411.0, 890.0)
        tool.sheet = upright
        assertEquals(null, tool.sight)
        session.tap(left)
        session.settle()
        val node = tool.panel!!.node
        assertEquals(JunctionSight(node, upright), tool.sight)
        // A shorter tab leaves room for the highest, so the map moves once.
        tool.sheet = upright.copy(minY = 500.0)
        assertEquals(JunctionSight(node, upright), tool.sight)
        tool.sheet = Bounds(0.0, 180.0, 360.0, 640.0)
        assertEquals(180.0, tool.sight?.sheet?.minY)
        tool.sheet = Bounds(0.0, 40.0, 411.0, 890.0)
        assertEquals(null, tool.sight)
        // On its side a phone has no way out over the top.
        tool.sheet = Bounds(125.0, 20.0, 765.0, 411.0)
        val center = Point(445.0, 205.0)
        val view = Camera(0.0, 0.0, 1.0)
        assertEquals(Camera(244.0, 0.0, 1.0), view.showing(tool.sight!!, Point(-100.0, -80.0), center))
        // A turn of the phone can leave it off the screen, past the panel.
        assertEquals(Camera(244.0, -135.0, 1.0), view.showing(tool.sight!!, Point(-100.0, -300.0), center))
        // One that shows already stays where it is.
        assertEquals(view, view.showing(tool.sight!!, Point(-400.0, 0.0), center))
    }

    @Test
    fun main() = checking {
        val session = bridged("Build")
        // session.stopDrawing()
        // session.junctions()
        session.stopDrawing()
        session.junctions()
        assertTrue(session.junction != null && session.tool?.stopsClock == true)
        // tap(CGPoint(x: 250, y: 400))
        // precondition(session.junction.panel == nil && session.notice != nil)
        session.tap(Point(250.0, 400.0))
        session.settle()
        assertTrue(session.junction?.panel == null && session.notice != null)
        // tap(left)
        // let panel = session.junction.panel!
        session.tap(left)
        session.settle()
        val panel = session.junction!!.panel!!
        // precondition(panel.turnShape == 1 && panel.trafficSummary.contains("U-turn"))
        assertTrue(panel.turnShape == 1u && panel.trafficSummary.contains("U-turn"))
        // precondition(panel.approaches.count == 3 && panel.lanes.count == 6)
        assertTrue(panel.approaches.size == 3 && panel.lanes.size == 6)
        // precondition(panel.entries.map(\.id) == panel.approaches.map(\.id))
        assertEquals(panel.approaches.map { it.id }, panel.entries.map { it.id })
        // precondition(panel.approaches.contains { $0.direction == "East" && $0.sign == 1 })
        assertTrue(panel.approaches.any { it.direction == "East" && it.sign == 1u })
        // let arm = panel.approaches.first { $0.direction == "North" }!
        val arm = panel.approaches.first { it.direction == "North" }
        // precondition(arm.exitOrder.last.map { arm.turns[$0] } == 0)
        assertEquals(0u, arm.turns[arm.exitOrder.last()])
        // precondition(arm.exitOrder.first.map { arm.turns[$0] } != 0)
        assertNotEquals(0u, arm.turns[arm.exitOrder.first()])
        // session.changeJunction(.sign(road: arm.road, kind: 2))
        // precondition(session.saved && session.junction.panel!.approaches.contains { $0.sign == 2 })
        session.junction!!.change(JunctionEdit.Sign(arm.road, 2u))
        session.settle()
        assertTrue(session.saved && session.junction!!.panel!!.approaches.any { it.sign == 2u })
        // session.changeJunction(.lights(on: true))
        // precondition(session.junction.panel!.lit && !session.status!.lamps.isEmpty)
        session.junction!!.change(JunctionEdit.Lights(true))
        session.settle()
        assertTrue(session.junction!!.panel!!.lit && session.status!!.lamps.isNotEmpty())
        // The kind comes before x and y. Lamps sit on the approach at the crossing.
        // let lamp = JunctionControl(lamps, at: 0)
        // precondition(hypot(lamp.point.x - point.x, lamp.point.y - point.y) < 20)
        val lamp = JunctionControl(session.status!!.lamps, 0)
        assertTrue(hypot(lamp.point.x - point.x, lamp.point.y - point.y) < 20)
        // session.export(session.slots[0].id)
        // precondition(lit.game.junction(node: panel.node)!.lit)
        session.export(session.slots[0].id)
        session.settle()
        val lit = Town.open(UUID.randomUUID(), session.document!!)
        assertTrue(lit.game.junction(panel.node)!!.lit)
        // session.undo()
        // precondition(session.junction.panel?.lit == false && session.status!.lamps.isEmpty)
        session.undo()
        session.settle()
        assertTrue(session.junction?.panel?.lit == false && session.status!!.lamps.isEmpty())
        // session.redo()
        // precondition(session.junction.panel?.lit == true && !session.status!.lamps.isEmpty)
        session.redo()
        session.settle()
        assertTrue(session.junction?.panel?.lit == true && session.status!!.lamps.isNotEmpty())
        // session.undo()
        // session.undo()
        // precondition(session.junction.panel?.lanes == panel.lanes)
        session.undo()
        session.settle()
        session.undo()
        session.settle()
        assertEquals(panel.lanes, session.junction?.panel?.lanes)
        // session.undo()
        // precondition(session.junction.panel == nil && !session.canUndo)
        session.undo()
        session.settle()
        assertTrue(session.junction?.panel == null && !session.canUndo)
        assertTrue(session.junction != null)
    }

    // A slide shows which ring the finger would pick. Only the lift opens it.
    @Test
    fun `a slide marks a ring and the lift opens it`() = checking {
        val session = bridged("Slide")
        session.junctions()
        val slide = Stroke(Point(200.0, 400.0), 1.05).moved(left)
        session.touch(slide, ended = false)
        session.settle()
        val tool = session.junction!!
        assertTrue(tool.hover != null && tool.panel == null)
        session.cancelTouch()
        assertNull(tool.hover)
        session.touch(slide, ended = false)
        session.touch(slide, ended = true)
        session.settle()
        assertTrue(tool.hover == null && tool.panel?.node != null)
        assertEquals(Hint("Tap a ring to edit the junction"), tool.hint)
        // Closing the panel keeps the tool open to choose another junction.
        tool.deselect()
        assertTrue(tool.panel == null && session.tool === tool)
    }

    // A town with no junction says how to make one.
    @Test
    fun `a town with no junction says how to make one`() = checking {
        val session = session(store("Empty"))
        session.load(Source.Import(river))
        session.settle()
        assertTrue(session.map!!.snapshot.junctions.isEmpty())
        session.junctions()
        assertEquals(Hint("Join three roads to make a junction"), session.junction!!.hint)
        // A tap that misses says so, but the hint keeps how to make one.
        session.tap(left)
        session.settle()
        assertEquals("Tap a highlighted junction", session.notice)
        assertEquals(Hint("Join three roads to make a junction"), session.junction!!.hint)
        // Back has nothing to take back, so it closes the tool.
        assertFalse(session.junction!!.canGoBack)
        session.back()
        assertNull(session.tool)
    }

    // Priority applies along the whole road and a sign overrides it.
    @Test
    fun `priority marks the road and reset leaves it`() = checking {
        val session = bridged("Priority")
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        val arm = tool.panel!!.approaches.first { it.direction == "North" }
        tool.change(JunctionEdit.Priority(arm.road, true))
        session.settle()
        assertTrue(tool.panel!!.approaches.first { it.road == arm.road }.priority && session.saved)
        tool.change(JunctionEdit.Sign(arm.road, 1u))
        session.settle()
        assertFalse(tool.panel!!.standard)
        tool.change(JunctionEdit.Reset)
        session.settle()
        val reset = tool.panel!!
        assertTrue(reset.standard && reset.approaches.first { it.road == arm.road }.priority)
        // A standard junction has nothing to reset.
        tool.change(JunctionEdit.Reset)
        session.settle()
        assertEquals(reset.revision, tool.panel!!.revision)
    }

    // The town plays, the junction tool stops it, and it goes on behind the
    // panel. One that was paused stays paused.
    @Test
    fun `the town goes on behind the panel if it ran before`() = checking {
        val session = bridged("Behind")
        session.stopDrawing()
        session.playing = true
        session.junctions()
        assertFalse(session.playing)
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        assertNotNull(tool.panel)
        assertTrue(session.playing && session.drawing, "It runs with the tool open")
        tool.deselect()
        assertFalse(session.playing, "It stops while the player picks another")
        session.tap(left)
        session.settle()
        session.stopDrawing()
        assertTrue(session.playing)

        session.playing = false
        session.junctions()
        session.tap(left)
        session.settle()
        assertFalse(session.playing)
        // The panel has its own Play.
        session.play(session.speed)
        assertTrue(session.playing)
    }

    @Test
    fun `the lights are watched and measured as the town goes on`() = checking {
        val session = bridged("Watched")
        session.stopDrawing()
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        tool.change(JunctionEdit.Lights(true))
        session.settle()
        assertNull(tool.lights, "Nobody looks at them yet")
        tool.watchLights()
        session.settle()
        val opened = assertNotNull(tool.lights)
        assertEquals(tool.panel!!.phases.size, opened.phases.size)
        assertEquals(1, opened.phases.count { it.active })
        session.step(60)
        session.settle()
        assertNotEquals(opened, tool.lights)
        val measured = tool.lights!!.sampleSeconds
        assertTrue(measured > 0)

        // A new timing is measured from the start.
        tool.change(JunctionEdit.Green(0u, tool.panel!!.phases[0].seconds + 2u))
        session.settle()
        assertEquals(0.0, tool.lights!!.sampleSeconds)

        // Undo does not stop the clock, and its timing is measured anew.
        session.playing = true
        session.undo()
        assertTrue(session.playing)
        session.settle()
        assertTrue(tool.lights!!.sampleSeconds < measured)
        session.playing = false
        tool.leaveLights()
        session.step(20)
        session.settle()
        assertNull(tool.lights)
        // On the map it does.
        session.stopDrawing()
        session.playing = true
        session.redo()
        assertFalse(session.playing)
    }

    // Lights bring automatic phases, which the player can change.
    @Test
    fun `phases change and come back to automatic`() = checking {
        val session = bridged("Phases")
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        tool.change(JunctionEdit.Lights(true))
        session.settle()
        val first = tool.panel!!
        assertTrue(first.lit && !first.manual && first.phases.size >= 2 && first.cycle > 0u)
        assertTrue(first.phases.all { it.peak == null && it.usedPercent == null })
        val seconds = first.phases[0].seconds
        tool.change(JunctionEdit.Green(0u, seconds + 2u))
        session.settle()
        assertEquals(seconds + 2u, tool.panel!!.phases[0].seconds)
        tool.change(JunctionEdit.AddPhase)
        session.settle()
        assertTrue(tool.panel!!.manual && tool.panel!!.phases.size == first.phases.size + 1)
        val added = tool.panel!!.phases.last()
        tool.change(JunctionEdit.Move(first.phases.size.toUInt(), true))
        session.settle()
        // The names number the phases, so compare what they let through.
        assertEquals(added.movements, tool.panel!!.phases[first.phases.size - 1].movements)
        val entry = first.entries.first()
        val before = tool.panel!!.phases[0].serves(entry.id)
        tool.change(JunctionEdit.Toggle(0u, entry.id))
        session.settle()
        assertNotEquals(before, tool.panel!!.phases[0].serves(entry.id))
        tool.change(JunctionEdit.Remove(0u))
        session.settle()
        assertEquals(first.phases.size, tool.panel!!.phases.size)
        tool.change(JunctionEdit.Automatic)
        session.settle()
        assertFalse(tool.panel!!.manual)
        // Lights off brings the signs back.
        tool.change(JunctionEdit.Lights(false))
        session.settle()
        assertTrue(!tool.panel!!.lit && session.status!!.lamps.isEmpty())
    }

    // Each road must keep a way out. A refused link says why and changes
    // nothing.
    @Test
    fun `a lane keeps one way out`() = checking {
        val session = bridged("Lanes")
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        val lane = tool.panel!!.entries.first { it.exits.size >= 2 }
        for (exit in lane.exits.dropLast(1)) {
            tool.change(JunctionEdit.Link(lane.id, exit))
            session.settle()
        }
        assertEquals(listOf(lane.exits.last()), tool.panel!!.entries.first { it.id == lane.id }.exits)
        val revision = tool.panel!!.revision
        cues.clear()
        tool.change(JunctionEdit.Link(lane.id, lane.exits.last()))
        session.settle()
        assertEquals(listOf(Cue.REFUSED), cues)
        assertEquals("Keep at least one way out of each road.", tool.message)
        assertEquals(revision, tool.panel!!.revision)
        // Undo inside the panel brings the links back.
        session.undo()
        session.settle()
        assertEquals(lane.exits.size - 1, tool.panel!!.entries.first { it.id == lane.id }.exits.size)
    }

    // The tool holds Undo and Redo during an edit.
    @Test
    fun `an edit holds undo until it is done`() = checking {
        val session = bridged("Busy")
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        tool.change(JunctionEdit.Lights(true))
        assertTrue(tool.busy && !session.canUndo)
        // A second edit while the first runs is dropped, as on iOS.
        tool.change(JunctionEdit.Lights(false))
        session.settle()
        assertTrue(!tool.busy && session.canUndo && tool.panel!!.lit)
    }

    // Undo holds the panel until it has read the junction back, as iOS
    // does, so an edit tapped in between is not sent to a town that
    // changed under it and refused.
    @Test
    fun `undo holds the panel until the junction is read back`() = checking {
        val session = bridged("Replay")
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        val road = tool.panel!!.approaches.first().road
        tool.change(JunctionEdit.Sign(road, 2u))
        session.settle()
        cues.clear()
        session.undo()
        assertTrue(tool.busy && !session.canUndo && !session.canRedo)
        assertFalse(tool.change(JunctionEdit.Sign(road, 1u)))
        session.settle()
        assertFalse(Cue.REFUSED in cues)
        assertTrue(!tool.busy && session.canRedo)
        val undone = tool.panel!!
        assertEquals(0u, undone.approaches.first { it.road == road }.sign)
        // Redo holds it the same way.
        session.redo()
        assertTrue(tool.busy)
        session.settle()
        assertEquals(2u, tool.panel!!.approaches.first { it.road == road }.sign)
        assertNotEquals(undone.revision, tool.panel!!.revision)
    }

    // An edit from a panel whose tool has closed changes nothing, as the
    // iOS panel edits only while the junction bar is open.
    @Test
    fun `a closed tool edits nothing`() = checking {
        val session = bridged("Closed")
        session.junctions()
        session.tap(left)
        session.settle()
        val tool = session.junction!!
        val revision = tool.panel!!.revision
        session.stopDrawing()
        tool.change(JunctionEdit.Sign(tool.panel!!.approaches.first().road, 2u))
        session.settle()
        assertEquals(revision, session.ask { it.junction(tool.panel!!.node) }!!.revision)
    }

    // A motorway lane refused a link hears the motorway rule.
    @Test
    fun `a motorway lane says how motorway lanes run`() = checking {
        val session = session(store("Motorway"))
        session.load(Source.Import(river))
        session.settle()
        session.load(Source.AllTools("Motorway", freeBuild = true))
        session.settle()
        // A motorway that forks into two slip roads.
        val motorway = StreetTool.roads.first { it.name == "Motorway" }
        val slip = StreetTool.roads.first { it.name == "Slip road" }
        val fork = Point(400.0, 1500.0)
        for ((road, from, to) in listOf(
            Triple(motorway, Point(-400.0, 1500.0), fork),
            Triple(slip, fork, Point(800.0, 1500.0)),
            Triple(slip, fork, Point(800.0, 1620.0)),
        )) {
            session.street(road)
            session.settle()
            (session.tool as StreetTool).clearStart()
            session.touch(Stroke(from, 2.0), ended = true)
            session.settle()
            session.touch(Stroke(to, 2.0), ended = true)
            session.settle()
        }
        session.stopDrawing()
        session.settle()
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.junctions()
        session.touch(Stroke(fork, 2.0), ended = true)
        session.settle()
        val tool = session.junction!!
        assertTrue(tool.panel!!.motorway)
        // A lane that crosses the other lane's way is refused.
        val panel = tool.panel!!
        val links = panel.entries.flatMap { lane -> panel.exits.filter { it.id !in lane.exits }.map { lane.id to it.id } }
        for ((entry, exit) in links) {
            tool.change(JunctionEdit.Link(entry, exit))
            session.settle()
            if (Cue.REFUSED in cues) break
        }
        assertTrue(Cue.REFUSED in cues)
        assertEquals("Keep motorway lanes straight and clear of crossing traffic.", tool.message)
    }

    // The overview's queue opens the lanes of its junction, as on the web.
    @Test
    fun `the queue opens the lanes of its junction`() = checking {
        val session = bridged("Queue")
        session.stopDrawing()
        val progress = Progress(session, Inspection(session))
        val node = session.map!!.snapshot.junctions.first { it.x == 130f }.node
        val report = QueueAdvice("08:00", node, 130f, 400f, "", "")
        assertFalse(progress.reviewJunction(report.copy(node = UInt.MAX_VALUE), session.map!!))
        assertNull(session.tool)
        assertTrue(progress.reviewJunction(report, session.map!!))
        assertEquals(node, session.junction?.panel?.node)
        assertTrue(session.junction!!.showsLanes)
    }
}
