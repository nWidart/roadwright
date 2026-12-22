package com.playroadwright.game

import com.playroadwright.game.buildings.removeBuilding
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.progression.CommuteFeedback
import com.playroadwright.game.progression.DailyNotice
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.progression.mapHint
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.DayLink
import uniffi.roadwright_native.GoalRow
import uniffi.roadwright_native.GuideItem
import uniffi.roadwright_native.GuideStep
import uniffi.roadwright_native.NewTool
import uniffi.roadwright_native.QueueKind

// The guided card of a made-up town and the places its buttons lead to.
class GoalGuideCheck {
    private suspend fun Checking.open(name: String, town: ByteArray = fresh()): Progress {
        val store = store(name)
        store.add(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        session.settle()
        progress.readGoals()
        return progress
    }

    private fun fresh() = Town.create(StartMap.Seed(0u), "Fresh").export()

    // A short street from the end of the first road of the town.
    private fun Session.lane(across: Double, down: Double = 60.0) {
        val road = map!!.roads.first().line
        street()
        touch(Stroke(Point(road[0].toDouble(), road[1].toDouble()), 1.0), ended = true)
        touch(Stroke(Point(road[0] + across, road[1] + down), 1.0), ended = true)
    }

    private val Progress.guide: List<GuideItem> get() = goals!!.card!!.guide

    private fun List<GuideItem>.button(label: String) =
        flatMap { (it as? GuideItem.Buttons)?.buttons.orEmpty() }.first { it.label.startsWith(label) }.step

    @Test
    fun `the first street shows on the map until the roads change`() = checking {
        val progress = open("sketch")
        val session = progress.session
        assertEquals("0/5 goals", progress.goals!!.mapHint)
        assertNotNull(progress.guide.firstOrNull { it is GuideItem.Preview })
        val sketch = session.streetSketch
        assertNull(sketch.street)
        sketch.toggle(400.0, 800.0)
        session.settle()
        val street = sketch.street!!
        assertTrue(street.label.startsWith("350 m · $") && street.label.endsWith("Hide preview"), street.label)
        assertTrue(session.tool is StreetTool)
        // The whole street fits the view.
        val camera = session.camera!!
        assertTrue(abs(camera.x - (street.fromX + street.toX) / 2) < 0.01)
        assertTrue(camera.zoom * (street.toX - street.fromX) <= 400)
        // The same button hides it, and leaves the tool in the hand.
        sketch.toggle(400.0, 800.0)
        assertNull(sketch.street)
        assertTrue(session.tool is StreetTool)

        session.stopDrawing()
        sketch.toggle(400.0, 800.0)
        session.settle()
        session.touch(Stroke(Point(street.fromX.toDouble(), street.fromY.toDouble()), 1.0), ended = true)
        session.touch(Stroke(Point(street.toX.toDouble(), street.toY.toDouble()), 1.0), ended = true)
        session.settle()
        assertTrue(session.canUndo)
        assertNull(sketch.street)
        session.stopDrawing()

        // Folding the guide hides the sketch with it.
        session.undo()
        session.settle()
        sketch.toggle(400.0, 800.0)
        session.settle()
        progress.foldGuide(true)
        assertTrue(progress.guideFolded && sketch.street == null)
    }

    @Test
    fun `the goals go with the map they were read from`() = checking {
        val progress = open("goals")
        val session = progress.session
        assertNotNull(progress.goals)
        session.load(Source.New(StartMap.Seed(3u), "Another"))
        session.settle()
        assertNull(progress.goals)
        assertNull(progress.levelUp)
    }

    @Test
    fun `each button of a guided trip lands where the web's does`() = checking {
        val progress = open("trip", grown("level-2"))
        val session = progress.session
        val inspector = { progress.inspection.inspector }
        val map = session.map!!
        val guide = progress.guide
        val stops = guide.firstNotNullOf { (it as? GuideItem.Stops)?.stops }
        assertEquals("Home", stops.first().label)
        assertEquals("Job", stops.last().label)

        assertTrue(progress.take(guide.button("Run fast"), map))
        assertTrue(session.playing && session.speed == Playback.Speed.FAST)
        session.playing = false

        // Follow opens the worker and keeps the camera on them.
        assertTrue(progress.take(guide.button("Follow worker"), map))
        assertTrue(inspector().following && inspector().detail != null)
        progress.inspection.dismiss()

        // Home and Job open the building at its people.
        assertTrue(progress.take(stops.first().step, map))
        assertTrue(inspector().expanded && inspector().people)
        progress.inspection.dismiss()

        session.street()
        // Nothing leads away from an open tool.
        assertFalse(progress.take(GuideStep.RunFast, map))
        session.stopDrawing()
    }

    @Test
    fun `an unlock opens its tool with the right road`() = checking {
        val progress = open("unlocks")
        val session = progress.session
        val road = StreetTool.roads.last { it.level <= 1u }
        assertTrue(road != StreetTool.roads[0])
        progress.use(NewTool.Road(road.index))
        assertEquals(road, (session.tool as StreetTool).road)
        session.stopDrawing()
        progress.use(NewTool.RaisedRoads)
        assertTrue(session.tool is StreetTool)
        session.stopDrawing()
    }

    // Undo, Redo, a map tile and Free build change the town but not its
    // clock. The map waits for a new reading, and its buttons then work.
    @Test
    fun `an edit in a paused town asks for the goals again`() = checking {
        val progress = open("edits", grown("level-3"))
        val session = progress.session
        assertFalse(session.playing)
        val tick = session.status!!.tick
        suspend fun edited(name: String, edit: () -> Unit) {
            assertNotNull(progress.goals, name)
            edit()
            session.settle()
            assertNull(progress.goals, name)
            progress.readGoals()
            assertEquals(tick, session.status!!.tick, name)
            session.stopDrawing()
            val step = progress.guide.firstNotNullOf { (it as? GuideItem.Buttons)?.buttons?.first()?.step }
            assertTrue(progress.take(step, session.map!!), name)
            session.settle()
            session.stopDrawing()
        }
        edited("Free build") { progress.setFreeBuild(true) }
        edited("Street") { session.lane(-60.0) }
        assertTrue(session.canUndo)
        edited("Undo") { session.undo() }
        assertTrue(session.canRedo)
        edited("Redo") { session.redo() }
        val map = session.map!!
        val (column, row) = map.snapshot.unlockable
        edited("Map tile") { progress.unlockTile(column, row, map) }
        assertTrue(session.map!!.snapshot.unlocked.size > map.snapshot.unlocked.size)
    }

    // The comparison of a made-up town starts empty after an edit, where
    // that of Hamlet is not there at all.
    @Test
    fun `the next road edit brings the closed comparison back`() = checking {
        val progress = open("comparison", grown("level-3"))
        val session = progress.session
        progress.setFreeBuild(true)
        // A save holds no trips, so play a day to compare with.
        session.step(2400)
        session.lane(-60.0)
        session.settle()
        session.stopDrawing()
        session.settle()
        assertEquals(0u, progress.roadReport()!!.repair!!.matched)
        repeat(8) { if (progress.commutes !is CommuteFeedback.Showing) { session.step(600); session.settle() } }
        val shown = progress.commutes as CommuteFeedback.Showing
        val repair = progress.roadReport()!!.repair!!
        assertEquals(repair.matched, shown.sample.count)
        assertEquals(repair.after, shown.sample.after)
        progress.commutes = progress.commutes.close()
        session.step(600)
        session.settle()
        assertTrue(progress.commutes is CommuteFeedback.Dismissed)
        session.lane(-120.0, -60.0)
        session.settle()
        session.stopDrawing()
        session.settle()
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
        repeat(8) { if (progress.commutes !is CommuteFeedback.Showing) { session.step(600); session.settle() } }
        assertTrue(progress.commutes is CommuteFeedback.Showing)
    }

    // The same old edit has nobody left to compare, which is no new edit.
    @Test
    fun `a closed comparison stays closed when its people are gone`() = checking {
        val progress = open("gone", grown("level-3"))
        val session = progress.session
        progress.setFreeBuild(true)
        session.step(2400)
        session.lane(-60.0)
        session.settle()
        session.stopDrawing()
        session.settle()
        repeat(8) { if (progress.commutes !is CommuteFeedback.Showing) { session.step(600); session.settle() } }
        assertTrue(progress.commutes is CommuteFeedback.Showing)
        progress.commutes = progress.commutes.close()
        for (lot in session.map!!.lots) {
            if (progress.roadReport()!!.repair!!.matched == 0u) break
            session.enqueue { session.ask { it.buildingTarget(lot.plot.x, lot.plot.y) }?.let { session.removeBuilding(it) } }
            session.settle()
        }
        assertEquals(0u, progress.roadReport()!!.repair!!.matched)
        assertTrue(progress.commutes is CommuteFeedback.Dismissed)
        // A new road and taking it back are both new edits.
        session.lane(-120.0, -60.0)
        session.settle()
        session.stopDrawing()
        session.settle()
        assertEquals(CommuteFeedback.Waiting, progress.commutes)
    }

    @Test
    fun `a goal names the workplace whose shifts two workers missed`() = checking {
        // Millbrook, with the bus line that ios/roundtrip.mjs gives it.
        val progress = open("shift", File(System.getProperty("roadwright.town") + ".bus").readBytes())
        val session = progress.session
        assertEquals(5u, session.status!!.level)
        fun hint() = progress.goals!!.card!!.rows.filterIsInstance<GoalRow.Part>()
            .firstOrNull { "missed two start deadlines" in it.label }
        assertNull(hint())
        session.step(3000)
        session.settle()
        progress.readGoals()
        val late = hint()!!
        assertEquals("Show workplace and workers", late.showLabel)
        assertTrue(progress.take(late.show!!, session.map!!))
    }

    @Test
    fun `a queue opens its junction, or its place when that is gone`() = checking {
        val progress = open("queues", grown("day-12"))
        val session = progress.session
        assertTrue(progress.roadReport()!!.queues.isEmpty())
        session.step(4300)
        session.settle()
        val report = progress.roadReport()!!
        val rush = report.queues.single { it.kind == QueueKind.LAST_RUSH }
        val map = session.map!!
        // A queue the report no longer has opens nothing.
        assertFalse(progress.openQueue(rush.copy(kind = QueueKind.BEFORE_EDIT), map))
        assertNull(session.tool)
        assertTrue(progress.openQueue(rush, map))
        session.settle()
        val junctions = session.tool as JunctionTool
        assertEquals(rush.node, junctions.panel?.node)
        assertTrue(junctions.showsLanes)
        // A junction the player picks next opens on its signs, as always.
        junctions.select(junctions.panel)
        assertFalse(junctions.showsLanes)
        session.stopDrawing()
        // The day's note leads to the report, not to the map.
        val notice = DailyNotice(session.ask { it.progression().dayReport }!!, map.snapshot.revision)
        assertEquals(DayLink.RoadReport, notice.report.note?.link)
        assertTrue(progress.leads(notice))
    }
}
