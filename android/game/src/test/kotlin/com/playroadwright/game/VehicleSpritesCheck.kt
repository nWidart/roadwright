package com.playroadwright.game

import com.playroadwright.game.scenery.ArtShape
import com.playroadwright.game.scenery.ShapeCoat
import com.playroadwright.game.scenery.VehicleArt
import com.playroadwright.game.scenery.VehicleKind
import com.playroadwright.game.scenery.VehicleLook
import kotlin.math.PI
import kotlin.math.nextDown
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import uniffi.roadwright_native.deckStarts

class VehicleSpritesCheck {
    // Cars in three colours, and a van twice as long in one.
    private val art = VehicleArt(detailFrom = 2f, listOf(kind(4f, 2f, looks = 3), kind(8f, 2f, looks = 1)))

    private fun kind(length: Float, width: Float, looks: Int) = VehicleKind(
        length, width,
        List(looks) { VehicleLook(it, listOf(ShapeCoat(fill = it, shapes = listOf(ArtShape(box = floatArrayOf(-length, -width / 2, length, width)))))) })

    @Test
    fun cornersTurnWithTheVehicle() {
        // A car at (10, 20), turned a quarter to face down the screen.
        val pose = floatArrayOf(10f, 20f, (PI / 2).toFloat(), 7f, 1f)
        val placed = VehiclePose().place(pose, pose, 0, 1f)
        assertEquals(1, placed.kind)
        assertEquals(7, placed.paint)
        val out = FloatArray(9)
        placed.corners(out, 1, -4f, -1f, 2f, 1f)
        assertNear(floatArrayOf(0f, 11f, 16f, 11f, 22f, 9f, 22f, 9f, 16f), out)
    }

    @Test
    fun vehiclesGrowWhenFarAway() {
        assertEquals(1f, VehiclePose.growth(3.0))
        assertEquals(1f, VehiclePose.growth(0.8))
        assertEquals(1.6f, VehiclePose.growth(0.5))
        assertEquals(2f, VehiclePose.growth(0.03))
    }

    @Test
    fun aSheetHasTheScaleOfTheScreenOrTwiceIt() {
        assertEquals(2f, VehicleSheet.scale(2f))
        assertEquals(4f, VehicleSheet.scale(2.1f))
        assertEquals(0.25f, VehicleSheet.scale(0.03f))
        // Nothing sharper is worth its memory.
        assertEquals(32f, VehicleSheet.scale(40f))
    }

    @Test
    fun eachLookHasItsPlaceInTheSheet() {
        for (detailed in listOf(false, true)) {
            for (scale in VehicleSheet.SCALES) {
                val sheet = VehicleSheet(art, scale, detailed)
                assertEquals(if (detailed) 8 else 4, sheet.all.size)
                val boxes = sheet.all.map { sprite ->
                    val pad = VehicleSheet.PAD - 0.001f
                    floatArrayOf(
                        sprite.x - sprite.length * scale - pad, sprite.y - sprite.breadth * scale / 2 - pad,
                        sprite.x + pad, sprite.y + sprite.breadth * scale / 2 + pad)
                }
                for ((i, a) in boxes.withIndex()) {
                    assertTrue(a[0] >= 0 && a[1] >= 0 && a[2] <= sheet.width && a[3] <= sheet.height, "sprite $i at $scale")
                    for (b in boxes.drop(i + 1)) {
                        assertTrue(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], "sprite $i at $scale is alone")
                    }
                }
            }
        }
    }

    @Test
    fun aVehicleKeepsItsLookAndLightsItsBrakes() {
        val sheet = VehicleSheet(art, 4f, detailed = true)
        fun texture(paint: Int, brakes: Boolean) = FloatArray(8).also { sheet.texture(it, 0, 0, paint, brakes) }
        // Paint 4 is the second of the three looks again.
        assertContentEquals(texture(1, false), texture(4, false))
        // The lit car sits a row lower: 2 m at 4 pixels, and the clear edge.
        val lit = texture(1, true)
        assertNear(texture(1, false).mapIndexed { i, v -> if (i % 2 == 0) v else v + 12 }.toFloatArray(), lit)
        // The sheet for far away has no lights.
        val plain = VehicleSheet(art, 1f, detailed = false)
        val far = FloatArray(16)
        plain.texture(far, 0, 0, 1, brakes = true)
        plain.texture(far, 8, 0, 1, brakes = false)
        assertContentEquals(far.copyOfRange(0, 8), far.copyOfRange(8, 16))
    }

    @Test
    fun quadsFillCallsOfTheirSize() {
        val sheet = VehicleSheet(art, 4f, detailed = false)
        // A car, a van, a car out of sight and a car, all facing east.
        val positions = floatArrayOf(
            0f, 0f, 0f, 0f, 0f,
            10f, 0f, 0f, 0f, 1f,
            1000f, 0f, 0f, 0f, 0f,
            20f, 5f, 0f, 2f, 0f,
        )
        val calls = mutableListOf<Pair<FloatArray, FloatArray>>()
        val quads = VehicleQuads(call = 2)
        fun fill(left: Float, right: Float) = quads.fill(sheet, positions, positions, 1.0, 1f, left, -50f, right, 50f) { corners, texture, count ->
            calls += corners.copyOf(count * 8) to texture.copyOf(count * 8)
        }
        fill(-50f, 50f)
        assertEquals(listOf(16, 8), calls.map { it.first.size })
        // The car of 4 m by 2 m behind its bumper at (20, 5), and two clear
        // pixels at 4 for each metre.
        assertNear(floatArrayOf(15.5f, 3.5f, 20.5f, 3.5f, 20.5f, 6.5f, 15.5f, 6.5f), calls[1].first)
        val expected = FloatArray(8)
        sheet.texture(expected, 0, kind = 1, paint = 0, brakes = false)
        assertNear(expected, calls[0].second.copyOfRange(8, 16))
        // Nothing in sight: no call at all.
        calls.clear()
        fill(500f, 600f)
        assertEquals(0, calls.size)
    }

    @Test
    fun aVehicleGrowsAroundItsMiddle() {
        val positions = floatArrayOf(0f, 0f, 0f, 0f, 0f)
        val sheet = VehicleSheet(art, 0.5f, detailed = false)
        VehicleQuads().fill(sheet, positions, positions, 0.1, 1f, -50f, -50f, 50f, 50f) { corners, _, _ ->
            assertEquals(-2f, (corners[0] + corners[2]) / 2, 1e-4f)
            val quad = sheet.quad(0)
            assertEquals(2 * (quad[2] - quad[0]), corners[2] - corners[0], 1e-4f)
        }
    }

    @Test
    fun eachLevelDrawsItsOwnVehicles() {
        // A deck takes over at the height that Rust gives for it.
        val starts = deckStarts()
        assertEquals(0, VehicleLevels.levelOf(0f))
        for ((i, start) in starts.withIndex()) {
            assertEquals(listOf(i, i + 1), listOf(start.nextDown(), start).map(VehicleLevels::levelOf))
        }
        assertEquals(starts.size, VehicleLevels.levelOf(starts.size + 0.4f))
        val levels = VehicleLevels()
        // With no traffic up high there is nothing to look up.
        assertNull(levels.place(FloatArray(0), 4, 1f))
        // Vehicle 1 leaves the ground in this step, and 3 stays on level 2.
        val raised = floatArrayOf(1f, 0f, 0.4f, 3f, 2f, 2f)
        assertContentEquals(byteArrayOf(0, 0, 0, 2), levels.place(raised, 4, 0f))
        val now = levels.place(raised, 4, 1f)!!
        assertContentEquals(byteArrayOf(0, 1, 0, 2), now)
        val positions = FloatArray(4 * VehiclePose.STRIDE) { if (it % VehiclePose.STRIDE == 0) (it / VehiclePose.STRIDE) * 10f else 0f }
        val sheet = VehicleSheet(art, 4f, detailed = false)
        fun drawn(level: Int, levels: ByteArray?): List<Int> {
            val seen = mutableListOf<Int>()
            VehicleQuads().fill(sheet, positions, positions, 1.0, 1f, -50f, -50f, 50f, 50f, levels, level) { corners, _, count ->
                for (i in 0 until count) seen += Math.round((corners[i * 8 + 2] - 0.5f) / 10)
            }
            return seen
        }
        assertEquals(listOf(listOf(0, 2), listOf(1), listOf(3)), (0..2).map { drawn(it, now) })
        assertEquals(listOf(4, 0, 0), (0..2).map { drawn(it, null).size })
        // A smaller town after a bigger one leaves nothing behind.
        assertSame(now, levels.place(floatArrayOf(0f, 1f, 1f), 2, 1f))
        assertContentEquals(byteArrayOf(1, 0, 0, 0), now)
    }

    @Test
    fun growingKeepsTheQuadsPlaced() {
        // 300 cars in a row: the arrays grow from 256 quads while they
        // hold the first ones, all in one call.
        val positions = FloatArray(300 * VehiclePose.STRIDE) {
            if (it % VehiclePose.STRIDE == 0) (it / VehiclePose.STRIDE).toFloat() else 0f
        }
        val counts = mutableListOf<Int>()
        val corners = FloatArray(300 * 8)
        val sheet = VehicleSheet(art, 4f, detailed = false)
        VehicleQuads(call = 600).fill(sheet, positions, positions, 1.0, 1f, -50f, -50f, 400f, 50f) { placed, _, count ->
            counts += count
            placed.copyInto(corners, endIndex = count * 8)
        }
        assertEquals(listOf(300), counts)
        // Each car's top left corner is the quad's, moved along by the car.
        for (car in 0 until 300) assertEquals(car - 4.5f, corners[car * 8], 1e-4f, "car $car")
    }

    @Test
    fun eachQuadIsTwoTriangles() {
        assertContentEquals(shortArrayOf(0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7), VehicleQuads.indices(2))
    }

    private fun assertNear(expected: FloatArray, actual: FloatArray) {
        assertEquals(expected.size, actual.size)
        for (i in expected.indices) assertEquals(expected[i], actual[i], 1e-4f, "value $i")
    }
}
