package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

// Where one vehicle is between two steps. Rust pairs each vehicle with its
// own previous pose, even when other vehicles disappear or the order
// changes. Both arrays use the same stride. One pose is placed again for
// every vehicle, so that a frame of traffic makes no garbage.
class VehiclePose {
    var x = 0f
        private set
    var y = 0f
        private set
    var heading = 0f
        private set
    var isBus = false
        private set
    // The two steps have the same place: the vehicle stands still.
    var stopped = false
        private set

    fun place(positions: FloatArray, motion: FloatArray, at: Int, blend: Float): VehiclePose {
        isBus = positions[at + 4] == 3f
        stopped = positions[at] == motion[at] && positions[at + 1] == motion[at + 1]
        val angle = positions[at + 2]
        if (blend >= 1) {
            x = positions[at]
            y = positions[at + 1]
            heading = angle
            return this
        }
        // Match the web renderer's acceleration correction and shortest turn.
        val curve = blend * (1 - blend)
        x = motion[at] + (positions[at] - motion[at]) * blend + motion[at + 3] * curve
        y = motion[at + 1] + (positions[at + 1] - motion[at + 1]) * blend + motion[at + 4] * curve
        val start = motion[at + 2]
        var turn = angle - start
        if (turn > PI) turn -= (2 * PI).toFloat()
        if (turn < -PI) turn += (2 * PI).toFloat()
        heading = start + turn * blend
        return this
    }

    // Place this pose on each vehicle in turn whose point lies inside
    // `left`, `top`, `right` and `bottom`, and run `action` for it.
    inline fun each(
        positions: FloatArray, motion: FloatArray, blend: Float,
        left: Float, top: Float, right: Float, bottom: Float, action: () -> Unit,
    ) {
        for (i in 0..positions.size - STRIDE step STRIDE) {
            place(positions, motion, i, blend)
            if (x < left || x > right || y < top || y > bottom) continue
            action()
        }
    }

    // Use the two simulation poses so the lights stay steady between ticks
    // and on pause. They only show close up.
    fun brakes(zoom: Double) = showsBrakes(zoom) && stopped

    // Where the corners of a rectangle in the vehicle's own metres, as
    // `body` gives them, land on the map: top left, top right, bottom right
    // and bottom left, as x and y from `at` in `out`.
    fun corners(out: FloatArray, at: Int, left: Float, top: Float, right: Float, bottom: Float) {
        val cos = cos(heading)
        val sin = sin(heading)
        out[at] = x + left * cos - top * sin
        out[at + 1] = y + left * sin + top * cos
        out[at + 2] = x + right * cos - top * sin
        out[at + 3] = y + right * sin + top * cos
        out[at + 4] = x + right * cos - bottom * sin
        out[at + 5] = y + right * sin + bottom * cos
        out[at + 6] = x + left * cos - bottom * sin
        out[at + 7] = y + left * sin + bottom * cos
    }

    companion object {
        const val STRIDE = 5

        // Brake lights show only this close.
        fun showsBrakes(zoom: Double) = zoom >= 3

        // Grow around the vehicle centre at town scale. Cap the footprint in dense queues.
        fun body(zoom: Double): Bounds {
            val scale = (0.8 / zoom).coerceIn(1.0, 2.0)
            return Bounds.of(-2.5 - 2.5 * scale, -1.5 * scale, 5 * scale, 3 * scale)
        }
    }
}
