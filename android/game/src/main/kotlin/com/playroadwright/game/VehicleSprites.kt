package com.playroadwright.game

import com.playroadwright.game.scenery.VehicleArt
import com.playroadwright.game.scenery.VehicleLook
import kotlin.math.ceil
import uniffi.roadwright_native.deckStarts

// Vehicles are drawn all at once, as quads that each show a sprite: a
// picture of the vehicle painted once. Drawing each vehicle on its own
// takes the phone several drawing steps, and thousands of vehicles then
// take most of a frame. A sheet has a sprite of every look at one size.
// Sheets come in sizes twice apart, so the screen never shrinks a sprite
// to less than half, which keeps its edges smooth.
class VehicleSheet(art: VehicleArt, val scale: Float, val detailed: Boolean) {
    // Where one sprite sits in the sheet: the front bumper of the vehicle
    // is at `x`, `y`, in pixels.
    class Sprite(val look: VehicleLook, val length: Float, val breadth: Float, val brakes: Boolean, val x: Float, val y: Float)

    // For each kind of vehicle its looks, each without and then with its
    // brake lights on.
    private val sprites: List<List<Sprite>>
    val all: List<Sprite> get() = sprites.flatten()
    val width: Int
    val height: Int
    // For each kind, the quad around its sprites in the vehicle's metres:
    // left, top, right and bottom.
    private val quads: List<FloatArray>
    // For each kind, the corners of its sprites in the sheet, eight
    // numbers each in the order of VehiclePose.corners.
    private val corners: List<FloatArray>

    init {
        var top = 0
        var widest = 0
        val made = mutableListOf<List<Sprite>>()
        val around = mutableListOf<FloatArray>()
        val places = mutableListOf<FloatArray>()
        for (kind in art.kinds) {
            val wide = ceil(kind.length * scale).toInt() + 2 * PAD
            val high = ceil(kind.width * scale).toInt() + 2 * PAD
            val row = kind.looks.flatMapIndexed { i, look ->
                (if (detailed) listOf(false, true) else listOf(false)).mapIndexed { lit, brakes ->
                    val y = top + (lit + 0.5f) * high
                    Sprite(look, kind.length, kind.width, brakes, i * wide + PAD + kind.length * scale, y)
                }
            }
            val reach = PAD / scale
            val quad = floatArrayOf(-kind.length - reach, -kind.width / 2 - reach, reach, kind.width / 2 + reach)
            around += quad
            places += FloatArray(row.size * 8).also { out ->
                row.forEachIndexed { i, sprite ->
                    val left = sprite.x + quad[0] * scale
                    val right = sprite.x + quad[2] * scale
                    val upper = sprite.y + quad[1] * scale
                    val lower = sprite.y + quad[3] * scale
                    floatArrayOf(left, upper, right, upper, right, lower, left, lower).copyInto(out, i * 8)
                }
            }
            made += row
            widest = maxOf(widest, wide * kind.looks.size)
            top += high * (if (detailed) 2 else 1)
        }
        sprites = made
        quads = around
        corners = places
        width = widest
        height = top
    }

    fun quad(kind: Int): FloatArray = quads[kind]

    // Put the corners of the sprite of one vehicle in `out` from `at`.
    fun texture(out: FloatArray, at: Int, kind: Int, paint: Int, brakes: Boolean) {
        val sprite = if (detailed) {
            paint % (sprites[kind].size / 2) * 2 + if (brakes) 1 else 0
        } else {
            paint % sprites[kind].size
        }
        corners[kind].copyInto(out, at, sprite * 8, sprite * 8 + 8)
    }

    companion object {
        // Clear pixels around each sprite, so that its neighbours never blend in.
        const val PAD = 2

        // The pixels for each metre of the sheets. Over the whole town a
        // vehicle is less than a pixel long.
        val SCALES = floatArrayOf(0.25f, 0.5f, 1f, 2f, 4f, 8f, 16f, 32f)

        // Which of them draws vehicles at `pixels` for each metre.
        fun scale(pixels: Float): Float = SCALES.firstOrNull { it >= pixels } ?: SCALES.last()
    }
}

// The level each vehicle drives on: 0 on the ground, 1 or 2 on a deck.
// `raised` is as in Status.
class VehicleLevels {
    private var levels = ByteArray(0)

    fun place(raised: FloatArray, vehicles: Int, blend: Float): ByteArray? {
        if (raised.isEmpty()) return null
        if (levels.size < vehicles) levels = ByteArray(vehicles) else levels.fill(0)
        for (i in 0..raised.size - 3 step 3) {
            levels[raised[i].toInt()] = levelOf(raised[i + 1] + (raised[i + 2] - raised[i + 1]) * blend).toByte()
        }
        return levels
    }

    companion object {
        // The height in levels where each deck starts, from Rust. A ramp
        // counts as raised as soon as it leaves the ground.
        private val starts: FloatArray by lazy { deckStarts().toFloatArray() }

        // The deck that is painted for a height in levels.
        fun levelOf(height: Float): Int = starts.count { height >= it }
    }
}

// The quads of one step's vehicles: their corners on the map and in the
// sheet, `call` vehicles at most at a time. The arrays grow with the
// traffic, up to one call's worth, and are kept, so a frame makes only a
// few small objects, and none for each vehicle.
class VehicleQuads(private val call: Int = CALL) {
    // Draws the first `count` quads of the arrays.
    fun interface Draw {
        fun quads(corners: FloatArray, texture: FloatArray, count: Int)
    }

    private val pose = VehiclePose()
    private var corners = FloatArray(0)
    private var texture = FloatArray(0)

    // Place every vehicle of `level` whose point is inside `left`, `top`,
    // `right` and `bottom` on the map, and hand the quads to `draw` each
    // time a call's worth is full, and at the end. `levels` has the level
    // of each vehicle, or is null when all of them are on the ground.
    fun fill(
        sheet: VehicleSheet, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float,
        left: Float, top: Float, right: Float, bottom: Float,
        levels: ByteArray? = null, level: Int = 0, brakes: Boolean = true, draw: Draw,
    ) {
        if (level > 0 && levels == null) return
        val growth = VehiclePose.growth(zoom)
        var count = 0
        for (i in 0..positions.size - VehiclePose.STRIDE step VehiclePose.STRIDE) {
            if (levels != null && levels[i / VehiclePose.STRIDE].toInt() != level) continue
            pose.place(positions, motion, i, blend)
            if (pose.x < left || pose.x > right || pose.y < top || pose.y > bottom) continue
            if (count == call) {
                draw.quads(corners, texture, count)
                count = 0
            }
            if (count * 8 == corners.size) grow()
            val quad = sheet.quad(pose.kind)
            // Grow around the middle of the vehicle.
            val middle = (quad[0] + quad[2]) / 2
            pose.corners(
                corners, count * 8, middle + (quad[0] - middle) * growth, quad[1] * growth,
                middle + (quad[2] - middle) * growth, quad[3] * growth)
            sheet.texture(texture, count * 8, pose.kind, pose.paint, brakes && pose.brakes(zoom))
            count++
        }
        if (count > 0) draw.quads(corners, texture, count)
    }

    private fun grow() {
        val quads = (corners.size / 8 * 2).coerceIn(minOf(256, call), call)
        corners = corners.copyOf(quads * 8)
        texture = texture.copyOf(quads * 8)
    }

    companion object {
        // Quads in one call. Their corners are counted in shorts.
        const val CALL = 8192

        // Two triangles for each of `call` quads, from its four corners.
        fun indices(call: Int) = ShortArray(call * 6) { (it / 6 * 4 + TRIANGLES[it % 6]).toShort() }

        private val TRIANGLES = intArrayOf(0, 1, 2, 0, 2, 3)
    }
}
