package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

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
    }

    @Test
    fun spritesHaveTheShapeOfTheBody() {
        // The body at scale 1, 5 m by 3 m behind the vehicle's point, as
        // each vehicle is drawn up close. The sprites follow its shape.
        assertEquals(Bounds(-5.0, -1.5, 0.0, 1.5), VehicleSprites.BODY)
        // Half the outline, 0.3 of the 3 m height, lies outside the body:
        // 0.45 m of the 5 m length. Two clear pixels follow.
        assertEquals(0.09 * 16 + 2, VehicleSprites.margin(16.0), 1e-9)
        // The sprite with its margin, in pixels.
        assertEquals(16 + 2 * 3.44, VehicleSprites.width(16.0), 1e-9)
        assertEquals(0.6 * 16 + 2 * 3.44, VehicleSprites.height(16.0), 1e-9)
        // The quad at zoom 1 for the 16 pixel sprite: the body with the
        // same margin in metres, 3.44 pixels of 16 for 5 m.
        val quad = VehicleSprites.quad(1.0, sixteen)
        val reach = 3.44 * 5 / 16
        assertEquals(-5 - reach, quad.minX, 1e-9)
        assertEquals(-1.5 - reach, quad.minY, 1e-9)
        assertEquals(reach, quad.maxX, 1e-9)
        assertEquals(1.5 + reach, quad.maxY, 1e-9)
        // Far out the body doubles, and so does the quad.
        val far = VehicleSprites.quad(0.1, sixteen)
        assertEquals(2 * quad.width, far.width, 1e-9)
        assertEquals(-2.5, far.midX, 1e-9)
    }

    @Test
    fun theAtlasHasARowForEachSize() {
        val atlas = VehicleAtlas()
        // Each row is as tall as its sprite, rounded up: 5, 5, 6, 8, 11,
        // 17, 29 and 54 pixels.
        assertContentEquals(intArrayOf(0, 5, 10, 16, 24, 35, 52, 81), atlas.tops)
        // The bus sits one car's width, rounded up, from the left.
        assertContentEquals(intArrayOf(5, 6, 7, 9, 14, 23, 42, 80), atlas.buses)
        assertEquals(160, atlas.width)
        assertEquals(135, atlas.height)
        val out = FloatArray(8)
        // The bus of 16 pixels, with its margin.
        atlas.texture(out, 0, 5, bus = true)
        assertArrayNear(floatArrayOf(23f, 35f, 45.88f, 35f, 45.88f, 51.48f, 23f, 51.48f), out)
        atlas.texture(out, 0, 5, bus = false)
        assertArrayNear(floatArrayOf(0f, 35f, 22.88f, 35f, 22.88f, 51.48f, 0f, 51.48f), out)
        // Every sprite fits its cell and the bitmap.
        for ((index, size) in VehicleSprites.SIZES.withIndex()) {
            assertTrue(atlas.buses[index] >= VehicleSprites.width(size))
            assertTrue(atlas.buses[index] + VehicleSprites.width(size) <= atlas.width)
            assertTrue(atlas.tops[index] + VehicleSprites.height(size) <= (atlas.tops.getOrNull(index + 1) ?: atlas.height))
        }
    }

    @Test
    fun quadsFillCallsOfTheirSize() {
        val atlas = VehicleAtlas()
        // A car, a bus, a car out of sight and a car, all facing east.
        val positions = floatArrayOf(
            0f, 0f, 0f, 0f, 1f,
            10f, 0f, 0f, 0f, 3f,
            1000f, 0f, 0f, 0f, 1f,
            20f, 5f, 0f, 0f, 1f,
        )
        val quads = VehicleQuads(atlas, call = 2)
        val calls = mutableListOf<Triple<Int, FloatArray, FloatArray>>()
        val size = sixteen
        quads.fill(positions, positions, 1.0, 1f, size, -50f, -50f, 50f, 50f) { corners, texture, count ->
            calls += Triple(count, corners.copyOf(count * 8), texture.copyOf(count * 8))
        }
        assertEquals(listOf(2, 1), calls.map { it.first })
        val quad = VehicleSprites.quad(1.0, size)
        val expected = FloatArray(8)
        VehiclePose().place(positions, positions, 15, 1f).corners(
            expected, 0, quad.minX.toFloat(), quad.minY.toFloat(), quad.maxX.toFloat(), quad.maxY.toFloat())
        assertArrayNear(expected, calls[1].second)
        atlas.texture(expected, 0, size, bus = true)
        assertArrayNear(expected, calls[0].third.copyOfRange(8, 16))
        // Nothing in sight: no call at all.
        calls.clear()
        quads.fill(positions, positions, 1.0, 1f, size, 500f, 500f, 600f, 600f) { _, _, count -> calls += Triple(count, FloatArray(0), FloatArray(0)) }
        assertEquals(0, calls.size)
    }

    @Test
    fun growingKeepsTheQuadsPlaced() {
        // 300 cars in a row: the arrays grow from 256 quads while they
        // hold the first ones, all in one call.
        val positions = FloatArray(300 * VehiclePose.STRIDE) {
            when (it % VehiclePose.STRIDE) {
                0 -> (it / VehiclePose.STRIDE).toFloat()
                4 -> 1f
                else -> 0f
            }
        }
        val counts = mutableListOf<Int>()
        val corners = FloatArray(300 * 8)
        VehicleQuads(VehicleAtlas(), call = 600).fill(positions, positions, 1.0, 1f, sixteen, -50f, -50f, 400f, 50f) { placed, _, count ->
            counts += count
            placed.copyInto(corners, endIndex = count * 8)
        }
        assertEquals(listOf(300), counts)
        val quad = VehicleSprites.quad(1.0, sixteen)
        // Each car's top left corner is the quad's, moved along by the car.
        for (car in 0 until 300) assertEquals(car + quad.minX.toFloat(), corners[car * 8], 1e-4f, "car $car")
    }

    @Test
    fun eachQuadIsTwoTriangles() {
        assertContentEquals(
            shortArrayOf(0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7),
            VehicleQuads.indices(2),
        )
    }

    // The index of the sprite 16 pixels long.
    private val sixteen = VehicleSprites.SIZES.indexOfFirst { it == 16.0 }

    private fun assertArrayNear(expected: FloatArray, actual: FloatArray) {
        assertEquals(expected.size, actual.size)
        for (i in expected.indices) assertEquals(expected[i], actual[i], 1e-4f, "value $i")
    }
}
