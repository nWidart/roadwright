package com.playroadwright.game

import kotlin.math.PI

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

    // Use the two simulation poses so the lights stay steady between ticks
    // and on pause. They only show close up.
    fun brakes(zoom: Double) = zoom >= 3 && stopped

    companion object {
        const val STRIDE = 5

        // Grow around the vehicle centre at town scale. Cap the footprint in dense queues.
        fun body(zoom: Double): Bounds {
            val scale = (0.8 / zoom).coerceIn(1.0, 2.0)
            return Bounds.of(-2.5 - 2.5 * scale, -1.5 * scale, 5 * scale, 3 * scale)
        }
    }
}
