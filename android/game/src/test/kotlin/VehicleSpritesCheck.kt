package com.playroadwright.game

import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertEquals

class VehicleSpritesCheck {
    @Test
    fun cornersTurnWithTheVehicle() {
        // A car at (10, 20), turned a quarter to face down the screen.
        val pose = floatArrayOf(10f, 20f, (PI / 2).toFloat(), 0f, 1f)
        val placed = VehiclePose().place(pose, pose, 0, 1f)
        val out = FloatArray(9)
        placed.corners(out, 1, -4f, -1f, 2f, 1f)
        val expected = floatArrayOf(11f, 16f, 11f, 22f, 9f, 22f, 9f, 16f)
        for (i in expected.indices) assertEquals(expected[i], out[1 + i], 1e-5f, "value $i")
        assertEquals(0f, out[0])
    }

    @Test
    fun spritesFitTheSizeOnScreen() {
        // At zoom 1 a car is 5 m long: 10 pixels at 2 pixels to a point.
        assertEquals(16.0, VehicleSprites.SIZES[VehicleSprites.size(1.0, 2.0)])
        // A car exactly as long as a sprite takes that one.
        assertEquals(8.0, VehicleSprites.SIZES[VehicleSprites.size(1.0, 1.6)])
        // The whole town: a vehicle is less than a pixel long.
        assertEquals(1.0, VehicleSprites.SIZES[VehicleSprites.size(0.03, 0.03 * 2.625)])
        assertEquals(0, VehicleSprites.size(0.03, 0.03))
        assertEquals(32.0, VehicleSprites.SIZES[VehicleSprites.size(2.9, 2.9 * 2)])
        // Longer than the largest sprite: draw each vehicle on its own.
        assertEquals(-1, VehicleSprites.size(2.0, 14.0))
        // Brake lights show from zoom 3, and sprites have none.
        assertEquals(-1, VehicleSprites.size(3.0, 3.0))
        // The outline reaches 0.09 of the length past the body, then two
        // clear pixels.
        assertEquals(3.44, VehicleSprites.margin(16.0), 1e-9)
    }
}
