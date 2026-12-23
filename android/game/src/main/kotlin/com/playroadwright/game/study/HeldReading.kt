package com.playroadwright.game.study

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.inspection.IdleTap
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayers
import kotlin.math.hypot
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.MapReading
import uniffi.roadwright_native.ReadingLayer
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.VehicleTarget

// A finger that rests on the map asks what is under it, about the open
// layer. It must never get in the way of a tap, a pan or a pinch: only one
// finger that stays put can ask, and only a finger that did get a reading
// is no tap any more. Use it from the session's thread.
class HeldReading(private val session: Session, private val layers: MapLayers) {
    // Only while the finger is down.
    var reading by mutableStateOf<MapReading?>(null)
        private set

    private var rest = IdleTap()
    private var used = false

    // Where the finger rests, in points of the screen. Null without one.
    val finger: Point? get() = rest.origin

    // `fingers` is how many are down now. A second one ends the hold for
    // good.
    fun down(at: Point, fingers: Int) {
        end()
        if (fingers == 1) rest = IdleTap(at)
    }

    // A small roll of the thumb is no move.
    fun moved(to: Point) {
        if (finger != null && !rest.accepts(to)) {
            used = false
            stop()
        }
    }

    // Take the reading away, as when the map moves by itself under the
    // finger. A finger that had one is still no tap.
    fun stop() {
        rest.cancel()
        reading = null
    }

    // The finger is up. Whether it got a reading, so that this is no tap.
    fun end(): Boolean = used.also {
        used = false
        stop()
    }

    // Read for as long as the finger rests. `ground` says what it points at
    // and how many points a metre has there. It gives nothing over what
    // tells its own story with a tap.
    suspend fun watch(wait: suspend (Duration) -> Unit = { delay(it) }, ground: () -> Pair<Point, Double>?) {
        val resting = rest
        var pause = DELAY
        while (true) {
            wait(pause)
            if (rest !== resting || finger == null) return
            val next = ground()?.let { (place, zoom) -> ask(place, zoom) }
            if (rest !== resting || finger == null) return
            if (next == null) {
                stop()
                return
            }
            used = true
            reading = next
            pause = AGAIN
        }
    }

    // What is at a point of the map, about the open layer.
    suspend fun ask(place: Point, zoom: Double): MapReading? {
        val layer = layers.overlay?.layer?.reading ?: ReadingLayer.NONE
        return session.ask { read(it, place, zoom, layer) }
    }

    companion object {
        // The same time as in the web game.
        val DELAY = 450.milliseconds
        val AGAIN = 1.seconds

        // First exactly at the point. A finger is wider than a pointer, so
        // when nothing is there, look as far around it as a finger covers.
        internal fun read(game: Game, place: Point, zoom: Double, layer: ReadingLayer): MapReading? {
            fun look(zoom: Double) = game.mapReading(place.x.toFloat(), place.y.toFloat(), zoom.toFloat(), layer)
            return look(zoom) ?: look(zoom * 0.4)
        }
    }
}

// The words of a reading, for the ear.
val MapReading.spoken: String get() = listOf(title, detail, status).filter { it.isNotEmpty() }.joinToString(". ")

// A bus is near this point of the map. It tells its own story with a tap.
fun Status.busNear(place: Point, zoom: Double): Boolean {
    val reach = maxOf(6.0, 12 / zoom)
    val pose = VehiclePose()
    return targets.indices.any { row ->
        val at = row * VehiclePose.STRIDE
        if (targets[row] !is VehicleTarget.Bus || at >= positions.size) return@any false
        pose.place(positions, motion, at, 1f)
        hypot(pose.x - place.x, pose.y - place.y) < reach
    }
}
