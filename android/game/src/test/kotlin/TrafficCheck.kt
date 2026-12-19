package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

// Ports ios/TrafficCheck.swift. The Swift check also compares painted
// pixels with a reference. That needs a canvas, which a plain JVM lacks.
class TrafficCheck {
    @Test
    fun checkTrafficRefresh() {
        fun check(screen: Int, expected: Float, lowPower: Boolean = false, thermal: Int = 0) {
            val range = TrafficRefresh.range(screen, lowPower, thermal)
            assertTrue(range.maximum == expected && range.preferred == expected)
            assertEquals(minOf(30f, expected), range.minimum)
        }
        check(60, 60f)
        check(120, 120f)
        check(144, 120f)
        check(0, 60f)
        check(24, 24f)
        check(120, 60f, lowPower = true)
        check(120, 60f, thermal = TrafficRefresh.SEVERE)
        check(120, 60f, thermal = TrafficRefresh.SEVERE + 1)
        // Not in the Swift check: a warm phone keeps its full rate.
        check(120, 120f, thermal = TrafficRefresh.SEVERE - 1)
    }

    // The rules of the Swift checkVehicleDrawing that need no pixels.
    @Test
    fun checkVehicleDrawing() {
        // Hold the final pose fixed. Only a stop at close zoom should light
        // the rear corners.
        val positions = floatArrayOf(7f, 5f, 0f, 0f, 0f)
        fun pose(previousX: Float, previousY: Float, blend: Float = 1f) =
            VehiclePose().place(positions, floatArrayOf(previousX, previousY, 0f, 0f, 0f), 0, blend)
        assertFalse(pose(6f, 5f).brakes(3.0))
        assertFalse(pose(7f, 4f).brakes(3.0))
        assertFalse(pose(7f, 5f).brakes(2.99))
        assertTrue(pose(7f, 5f).brakes(3.0))
        assertTrue(pose(7f, 5f, blend = 0.5f).brakes(3.0))
    }
}
