package com.playroadwright

import android.os.SystemClock
import android.view.MotionEvent
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import androidx.compose.ui.graphics.toArgb
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config

// A finger that rests on the map reads what is under it, and gets in the
// way of nothing else that a finger does there.
class HeldReadingPictures : Pictures() {
    private val Picture.held get() = model.study.held

    // Fingers on the map, in dp. Each has its own index.
    private class Hand(private val picture: Picture) {
        private val density = picture.activity.resources.displayMetrics.density
        private val down = SystemClock.uptimeMillis()
        private val at = mutableListOf<Pair<Float, Float>>()

        private fun send(action: Int) {
            val properties = at.indices.map { MotionEvent.PointerProperties().apply { id = it } }.toTypedArray()
            val places = at.map { (x, y) -> MotionEvent.PointerCoords().apply { this.x = x * density; this.y = y * density; pressure = 1f; size = 1f } }
            val event = MotionEvent.obtain(
                down, SystemClock.uptimeMillis(), action, at.size, properties, places.toTypedArray(), 0, 0, 1f, 1f, 0, 0,
                0, 0)
            picture.activity.window.decorView.dispatchTouchEvent(event)
            event.recycle()
            pause(16)
        }

        fun pause(ms: Long) = Picture.frames(Duration.ofMillis(ms))

        fun down(x: Float, y: Float) {
            at += x to y
            val index = at.lastIndex
            send(if (index == 0) MotionEvent.ACTION_DOWN else MotionEvent.ACTION_POINTER_DOWN or (index shl MotionEvent.ACTION_POINTER_INDEX_SHIFT))
        }

        fun move(index: Int, x: Float, y: Float) {
            at[index] = x to y
            send(MotionEvent.ACTION_MOVE)
        }

        fun up() {
            val index = at.lastIndex
            send(if (index == 0) MotionEvent.ACTION_UP else MotionEvent.ACTION_POINTER_UP or (index shl MotionEvent.ACTION_POINTER_INDEX_SHIFT))
            at.removeAt(index)
        }
    }

    // A home in the middle of the screen, a little below the key of a layer.
    private fun Picture.home(zoom: Double = 1.6): Pair<Float, Float> {
        open(playtest("level-5"))
        step(1000)
        val home = session.map!!.lots.first { it.plot.model == 0u }.plot
        session.camera = Camera(home.x.toDouble(), home.y.toDouble(), zoom)
        settle()
        return map.width / 2f / activity.resources.displayMetrics.density to map.height / 2f / activity.resources.displayMetrics.density
    }

    private fun Picture.rest(x: Float, y: Float): Hand {
        val hand = Hand(this)
        hand.down(x, y)
        hand.pause(500)
        Picture.run("the reading") { held.reading != null }
        return hand
    }

    // Take the picture while the finger is down, and lift it.
    private fun Picture.read(x: Float, y: Float, name: String) {
        val hand = rest(x, y)
        take(name)
        hand.up()
        assertNull(held.reading)
    }

    @Test fun building() = app {
        val (x, y) = home()
        read(x, y, "held-reading")
        settle()
        assertNull("A finger that read is no tap", model.inspection.inspector.request)
    }

    @Test fun noise() = app {
        val (x, y) = home()
        model.progress.layers.showLayer(MapLayer.NOISE)
        settle()
        read(x, y, "held-reading-noise")
    }

    @Test fun road() = app {
        val (x, y) = home()
        val road = session.map!!.roads.maxBy { it.bounds.width + it.bounds.height }
        session.camera = Camera(road.bounds.midX, road.bounds.midY, 1.6)
        model.progress.layers.showLayer(MapLayer.CONGESTION)
        settle()
        read(x, y, "held-reading-road")
    }

    @Config(qualifiers = "+land")
    @Test fun landscape() = app {
        val (x, _) = home()
        model.progress.layers.showLayer(MapLayer.NOISE)
        settle()
        val home = session.camera!!
        session.camera = home.copy(y = home.y - 100 / home.zoom)
        settle()
        read(x, map.height / 2f / activity.resources.displayMetrics.density + 100, "held-reading-landscape")
    }

    @Config(fontScale = 2f)
    @Test fun largest() = app {
        val (x, y) = home()
        model.progress.layers.showLayer(MapLayer.LOGISTICS)
        settle()
        read(x, y, "held-reading-large")
    }

    // There is less room between the bars than the card needs, so it goes
    // over them and none of it is lost under the key.
    @Config(qualifiers = "+land", fontScale = 2f)
    @Test fun lowAndLargest() = app {
        home()
        model.progress.layers.showLayer(MapLayer.LOGISTICS)
        settle()
        // Beside the key, which lies over the middle.
        val side = 240.0
        session.camera = session.camera!!.let { it.copy(x = it.x + side / it.zoom) }
        settle()
        val density = activity.resources.displayMetrics.density
        val hand = rest(map.width / density / 2 - side.toFloat(), map.height / density / 2)
        take("held-reading-low-large")
        val card = checkNotNull(map.reading.place)
        // Its edges have no words on them.
        for (x in listOf(card.minX + 12, card.midX, card.maxX - 12)) assertEquals("At $x", paper.toArgb(), colour(x, card.minY + 4))
        for (y in listOf(card.midY, card.maxY - 12)) assertEquals("At $y", paper.toArgb(), colour(card.maxX - 4, y))
        hand.up()
    }

    // The map moves by itself under a finger that has its reading. The
    // lift is still no tap.
    @Test fun `a reading that the map took away is no tap`() = app {
        val (x, y) = home()
        val hand = rest(x, y)
        session.camera = session.camera!!.let { it.copy(x = it.x + 5) }
        settle()
        assertNull(held.reading)
        hand.up()
        settle()
        assertNull(model.inspection.inspector.request)
    }

    @Test fun `a tap still opens the card`() = app {
        val (x, y) = home()
        val hand = Hand(this)
        hand.down(x, y)
        hand.pause(200)
        hand.up()
        hand.pause(1000)
        settle()
        assertNotNull(model.inspection.inspector.detail)
        assertNull(held.reading)
    }

    @Test fun `a pan moves the map and reads nothing`() = app {
        val (x, y) = home()
        val before = session.camera!!
        val hand = Hand(this)
        hand.down(x, y)
        for (step in 1..5) hand.move(0, x + 10f * step, y)
        hand.pause(1000)
        assertNull(held.reading)
        assertNotEquals(before, session.camera)
        hand.up()
        settle()
        assertNull(model.inspection.inspector.request)

        // A reading gives way to a pan that starts late.
        session.camera = before
        settle()
        val late = rest(x, y)
        val then = session.camera!!
        for (step in 1..5) late.move(0, x, y + 10f * step)
        assertNull(held.reading)
        assertEquals(then.y - 50 / then.zoom, session.camera!!.y, 1e-6)
        late.up()
    }

    @Test fun `a pinch takes the reading away for good`() = app {
        val (x, y) = home()
        val hand = rest(x, y)
        hand.down(x + 80, y)
        assertNull(held.reading)
        hand.pause(1500)
        assertNull(held.reading)
        val before = session.camera!!.zoom
        hand.move(1, x + 160, y)
        assertTrue(session.camera!!.zoom > before)
        hand.up()
        hand.pause(1500)
        assertNull(held.reading)
        hand.up()
        settle()
        assertNull(model.inspection.inspector.request)
    }

    // The map goes with the car under a finger that rests, and goes on.
    @Test fun `a hold does not stop following a car`() = app {
        val (x, y) = home()
        val hand = Hand(this)
        hand.down(x, y)
        val camera = session.camera!!
        session.camera = camera.copy(x = camera.x + 5)
        hand.pause(1000)
        assertNull(held.reading)
        assertEquals(camera.x + 5, session.camera!!.x, 1e-9)
        hand.up()
    }

    // With a tool open the finger draws, and the magnifier shows.
    @Test fun `a tool keeps its finger`() = app {
        val (x, y) = home()
        session.street()
        settle()
        hold(x, y) {
            Picture.frames(Duration.ofMillis(1000))
            assertNull(held.reading)
            assertNotNull(scene.finger)
        }
    }
}
