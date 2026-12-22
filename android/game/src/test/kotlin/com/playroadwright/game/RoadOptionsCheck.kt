package com.playroadwright.game

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.OverlayGeometry
import com.playroadwright.game.roads.RoadOptions
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.allTools
import com.playroadwright.game.roads.canElevate
import com.playroadwright.game.roads.chooseRoadHeight
import com.playroadwright.game.roads.fingerEnd
import com.playroadwright.game.roads.options
import com.playroadwright.game.roads.parallelGap
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.showsRoadHeights
import com.playroadwright.game.roads.street
import com.playroadwright.game.roads.streetHint
import com.playroadwright.game.roads.summary
import com.playroadwright.game.towns.Town
import java.util.UUID
import kotlin.math.cos
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.StreetShape
import uniffi.roadwright_native.stepStreetRadius

// Ports ios/RoadOptionsCheck.swift. The Swift check also measures the
// Undo and Redo buttons, which only a screen can do.
class RoadOptionsCheck {
    @Test
    fun checkRoadOptions() = checking {
        val road = listOf(2f, 30f, 8f, 0f, 0f, 100f, 0f)
        assertEquals(42, parallelGap(listOf(100f, 42f, 0f, 42f), road))
        assertNull(parallelGap(listOf(0f, 42f, 100f, 55f), road))
        assertNull(parallelGap(listOf(110f, 42f, 200f, 42f), road))
        val zero = Point(0.0, 0.0)
        var options = RoadOptions()
        val tapEnd = Stroke(Point(80.0, 80.0), 2.0)
        assertEquals(StreetShape.Automatic, options.shape(tapEnd, zero))
        options = options.copy(smoothTaps = false)
        assertEquals(StreetShape.Straight, options.shape(tapEnd, zero))
        options = options.copy(shortTurn = true)
        assertEquals(StreetShape.Follow, options.shape(tapEnd, zero))
        options = options.copy(shortTurn = false, holding = true)
        options = options.copy(radius = stepStreetRadius(options.radius, true))
        assertTrue(options.settings.radius == 35f && options.shape(tapEnd, zero) == StreetShape.Follow)
        val bowed = Stroke(zero, 2.0).moved(Point(40.0, 30.0)).moved(Point(80.0, 0.0))
        assertEquals(StreetShape.Follow, options.shape(bowed, zero))
        val corner = Stroke(Point(40.0, 30.0), 2.0).moved(Point(80.0, 0.0))
        assertEquals(StreetShape.Bend(40f, 30f), options.shape(corner, zero))
        options = options.copy(assisted = false)
        assertTrue(options.settings.radius == null && options.shape(tapEnd, zero) == StreetShape.Straight)

        val store = store("Ramps")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        assertFalse(session.canElevate || session.showsRoadHeights)
        session.chooseRoadHeight(1)
        session.settle()
        assertEquals(0, session.roadMemory.options.level)
        allTools(session, store)
        assertTrue(session.canElevate)
        checkDirectDrawing()
        session.street(StreetTool.roads[3])
        fun tap(x: Double) = session.touch(Stroke(Point(x, 680.0), 2.0), ended = true)
        tap(470.0)
        session.settle()
        session.options = session.options.copy(flipped = true)
        assertTrue(session.showsRoadHeights)
        session.chooseRoadHeight(1)
        session.settle()
        assertTrue(session.options.startLevel == 0 && session.options.level == 1 && session.start?.x == 470.0)
        val money = session.status!!.budget
        session.touch(Stroke(Point(490.0, 680.0), 2.0), ended = true)
        session.settle()
        assertTrue(session.notice?.contains("40 m") == true && session.start?.x == 470.0 && !session.canUndo)
        val next = Stroke(Point(550.0, 680.0), 2.0)
        session.touch(next, ended = false)
        session.settle()
        val ramp = session.preview!!
        assertTrue(ramp.allowed && ramp.fromLevel == 0 && ramp.toLevel == 1, ramp.note)
        assertTrue(ramp.summary.contains("Climb") && ramp.summary.contains("Level 1"))
        session.cancelTouch()
        session.settle()
        assertTrue(session.preview == null && session.start?.x == 470.0 && session.options.flipped)
        tap(550.0)
        tap(630.0)
        session.settle()
        assertTrue(session.start?.x == 630.0 && session.options.startLevel == 1 && session.options.continuing)
        assertEquals(listOf<Byte>(1, 0, 1, 1), session.map!!.snapshot.levels.takeLast(4))
        assertTrue(session.map!!.directions.all { cos(it.angle) < 0 })
        session.undo()
        session.settle()
        assertTrue(session.start?.x == 550.0 && session.options.startLevel == 1 && session.options.flipped)
        assertEquals(money - ramp.cost, session.status!!.budget)
        session.undo()
        session.settle()
        assertTrue(session.start?.x == 470.0 && session.options.startLevel == 0 && !session.options.continuing)
        assertEquals(1, session.options.level, "Undo keeps the chosen destination level")
        session.touch(next, ended = false)
        session.settle()
        assertTrue(session.preview?.fromLevel == 0 && session.preview?.toLevel == 1)
        session.cancelTouch()
        session.redo()
        session.settle()
        assertTrue(session.start?.x == 550.0 && session.options.level == 1 && session.options.flipped)
        session.chooseRoadHeight(2)
        tap(630.0)
        session.settle()
        assertEquals(listOf<Byte>(1, 0, 2, 1), session.map!!.snapshot.levels.takeLast(4))
        val heights = session.map!!.roads.map { maxOf(it.from, it.to) }
        assertEquals(mapOf(0 to 2, 1 to 1, 2 to 1), heights.groupingBy { it }.eachCount())
        assertEquals(listOf(1, 2), session.map!!.scenery.decks.map { it.level.toInt() })
        session.export(session.slots[0].id)
        session.settle()
        output(".ramps.json").writeBytes(session.document!!)
        checkLevelWithoutRoads(session.document!!)
        session.clearStart()
        session.settle()
        assertTrue(session.start == null && !session.options.flipped && !session.options.continuing)
        // Done resets the options, which outlast the street tool until then.
        assertEquals(2, session.options.level)
        session.stopDrawing()
        session.settle()
        assertFalse(session.showsRoadHeights)
        session.street()
        session.settle()
        assertEquals(0, session.options.level)
    }

    // Keep the curve history out of the byte-for-byte web ramp comparison.
    private suspend fun Checking.checkDirectDrawing() {
        val store = store("Curves")
        val session = session(store)
        allTools(session, store)
        session.street()
        session.settle()
        val a = Point(470.0, 680.0)
        val b = Point(590.0, 680.0)
        var stroke = Stroke(a, 2.0).moved(Point(530.0, 655.0)).moved(b)
        session.touch(stroke, ended = false)
        session.settle()
        val curve = session.preview!!
        assertTrue(curve.allowed && curve.summary.contains("Bend") && curve.cost > 120, curve.note)
        assertTrue(session.start == null && !session.canUndo)
        session.cancelTouch()
        session.settle()
        assertTrue(session.start == null && session.preview == null && !session.canUndo)
        session.touch(stroke, ended = true)
        session.settle()
        assertTrue(session.start == curve.fingerEnd && session.canUndo)
        assertTrue(session.streetHint!!.contains("Continue"))
        val continuation = Stroke(Point(670.0, 710.0), 2.0)
        session.touch(continuation, ended = false)
        session.settle()
        val turn = session.preview!!
        assertTrue(turn.allowed && turn.summary.contains("Bend"), turn.note)
        session.touch(continuation, ended = true)
        session.settle()
        assertTrue(session.start == turn.fingerEnd && session.canUndo)
        session.undo()
        session.settle()
        assertEquals(curve.fingerEnd, session.start)
        session.undo()
        session.settle()
        assertTrue(session.start == a && !session.canUndo)
        session.clearStart()
        stroke = Stroke(a, 2.0).placingPin().moved(b)
        session.touch(stroke, ended = true)
        session.settle()
        assertTrue(session.start == b && !session.canUndo)
        session.touch(Stroke(a, 2.0), ended = true)
        session.settle()
        assertTrue(session.options.continuing)
        val built = session.map!!.snapshot.roads
        session.clearStart()
        session.touch(Stroke(Point(590.0, 590.0), 2.0), ended = true)
        session.settle()
        assertTrue(session.start?.y == 590.0 && !session.options.continuing)
        assertEquals(built, session.map!!.snapshot.roads)
    }

    // Without the ramp that ends on level 1, the map layer still has the
    // one to level 2 on that level.
    private fun checkLevelWithoutRoads(town: ByteArray) {
        val game = Town.open(UUID.randomUUID(), town).game
        val road = game.roadRemoval(510f, 680f, 4f)!!
        assertTrue(game.removeRoad(road.road, road.revision))
        val map = MapPaths(game.map())
        val decks = OverlayGeometry(game, MapLayer.CONGESTION, map).decks
        assertEquals(listOf(2, 0, 1), decks.map { it.size })
        assertEquals(2, decks[2].maxOf { maxOf(map.roads[it].from, map.roads[it].to) })
    }
}
