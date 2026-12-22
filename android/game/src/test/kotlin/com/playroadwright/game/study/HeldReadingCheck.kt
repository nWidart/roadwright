package com.playroadwright.game.study

import com.playroadwright.game.Checking
import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.settle
import java.io.File
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.yield
import uniffi.roadwright_native.ReadingKind
import uniffi.roadwright_native.ReadingLayer

// A finger that rests on the map, and every way in which it does not.
class HeldReadingCheck {
    private class Finger(checking: Checking) {
        private val scope = checking
        val session = checking.session(checking.store("Held"))
        val layers = MapLayers(session)
        val held = HeldReading(session, layers)
        val start = Point(50.0, 60.0)
        // How long the reader waits each time, and the word to go on.
        val waits = mutableListOf<Duration>()
        private val go = Channel<Unit>()
        var place = Point(0.0, 0.0)

        private lateinit var reader: Job

        fun press(fingers: Int = 1): Job {
            held.down(start, fingers)
            reader = scope.launch {
                held.watch({ waits += it; go.receive() }) { place to 1.6 }
            }
            return reader
        }

        // The wait is over. Come back when the reader waits again or is done.
        suspend fun pass() {
            val before = waits.size
            go.send(Unit)
            while (waits.size == before && reader.isActive) delay(1)
        }
    }

    private fun held(body: suspend Finger.() -> Unit) = checking {
        val finger = Finger(this)
        val file = File(System.getProperty("roadwright.playtests"), "level-5.json").readBytes()
        finger.session.load(Source.Import(file))
        finger.session.settle()
        val home = finger.session.map!!.lots[0].plot
        finger.place = Point(home.x.toDouble(), home.y.toDouble())
        finger.body()
    }

    @Test
    fun `a finger that rests reads a building, again and again`() = held {
        val job = press()
        yield()
        assertNull(held.reading, "Too early")
        pass()
        assertEquals(ReadingKind.BUILDING, held.reading?.kind)
        assertTrue(held.reading!!.spoken.startsWith(held.reading!!.title))
        pass()
        assertEquals(listOf(HeldReading.DELAY, HeldReading.AGAIN, HeldReading.AGAIN), waits)
        // A small roll of the thumb is no move.
        held.moved(Point(54.0, 63.0))
        assertTrue(held.reading != null)
        // It is no tap, and the next one starts afresh.
        assertTrue(held.end())
        assertTrue(held.reading == null && !held.end())
        job.cancel()
    }

    @Test
    fun `a tap, a pan and a pinch get none`() = held {
        press().cancel()
        assertFalse(held.end())

        var job = press()
        yield()
        held.moved(Point(80.0, 60.0))
        held.moved(start)
        pass()
        assertTrue(held.reading == null && !held.end())
        job.cancel()

        job = press(fingers = 2)
        yield()
        pass()
        assertTrue(held.reading == null && !held.end() && held.finger == null)
        job.cancel()
    }

    @Test
    fun `a pan or a second finger takes the reading away`() = held {
        var job = press()
        yield()
        pass()
        held.moved(Point(90.0, 60.0))
        assertTrue(held.reading == null && !held.end())
        job.cancel()

        job = press()
        yield()
        pass()
        held.down(Point(200.0, 200.0), 2)
        assertTrue(held.reading == null && !held.end())
        job.cancel()
    }

    // The map can move by itself, as when it follows a car.
    @Test
    fun `a map that moves takes the reading away, and the lift is no tap`() = held {
        val job = press()
        yield()
        pass()
        held.stop()
        assertTrue(held.reading == null && held.end())
        job.cancel()
    }

    @Test
    fun `it reads the open layer`() = held {
        val plain = held.ask(place, 1.6)!!
        layers.showLayer(MapLayer.NOISE)
        session.settle()
        assertTrue(held.ask(place, 1.6) != plain)
        assertNull(held.ask(Point(-90000.0, 0.0), 1.6))
    }

    // A finger is wider than a pointer, so beside a road it still reads it.
    @Test
    fun `a finger beside a road reads the road`() = held {
        val line = session.map!!.roads.maxBy { it.bounds.width + it.bounds.height }.line
        val b = line.size / 4 * 2
        val dx = line[b] - line[b - 2].toDouble()
        val dy = line[b + 1] - line[b - 1].toDouble()
        val length = hypot(dx, dy)
        val beside = Point(
            (line[b] + line[b - 2]) / 2 - dy / length * 10, (line[b + 1] + line[b - 1]) / 2 + dx / length * 10)
        assertEquals(ReadingKind.ROAD, session.ask { HeldReading.read(it, beside, 1.2, ReadingLayer.NONE) }?.kind)
    }
}
