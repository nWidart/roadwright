package com.playroadwright.game

import com.playroadwright.game.map.Bounds
import kotlin.math.ceil

// Small vehicles are drawn all at once, as quads that each show a sprite:
// a picture of the vehicle painted once, in the same look. Drawing each
// vehicle on its own takes the phone several drawing steps, and thousands
// of vehicles then take most of a frame. The sprites come in sizes twice
// apart, so the screen never shrinks one to less than half, which keeps
// its edges smooth. Big vehicles and brake lights are drawn one by one.
object VehicleSprites {
    // The body length of each size of sprite, in its pixels. Over the
    // whole town a vehicle is less than a pixel long, and a sprite shrunk
    // to less than half would lose some of its colour.
    val SIZES = doubleArrayOf(0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0)

    // Clear pixels around each sprite, so that its neighbours never blend in.
    const val PAD = 2.0

    // The outline is this share of the body height wide, for every vehicle.
    const val OUTLINE = 0.3

    // The body each sprite shows, at scale 1. Every other scale has the
    // same shape.
    val BODY = VehiclePose.body(1.0)

    // Which of SIZES draws the vehicles at this zoom, with `pixels` to a
    // metre on screen, or -1 to draw each vehicle on its own.
    fun size(zoom: Double, pixels: Double): Int {
        if (VehiclePose.showsBrakes(zoom)) return -1
        val length = VehiclePose.body(zoom).width * pixels
        return SIZES.indexOfFirst { it >= length }
    }

    // How far a sprite `size` pixels long reaches past the body on each
    // side, in its pixels. Half the outline lies outside the body. Then
    // come the clear pixels.
    fun margin(size: Double) = OUTLINE * BODY.height / 2 / BODY.width * size + PAD

    // The sprite with its margin, in its pixels.
    fun width(size: Double) = size + 2 * margin(size)

    fun height(size: Double) = BODY.height / BODY.width * size + 2 * margin(size)

    // The quad that shows sprite `size` at this zoom: the body and the
    // sprite's margin around it, in the vehicle's own metres.
    fun quad(zoom: Double, size: Int): Bounds {
        val body = VehiclePose.body(zoom)
        val reach = margin(SIZES[size]) * body.width / SIZES[size]
        return body.inset(-reach, -reach)
    }
}

// Where each sprite sits in the atlas bitmap, in pixels: a row for each
// of SIZES, with the car at the left and the bus beside it.
class VehicleAtlas {
    val tops = IntArray(VehicleSprites.SIZES.size)
    val buses = IntArray(VehicleSprites.SIZES.size)
    val width: Int
    val height: Int
    // The corners of every sprite, as `texture` gives them: for each size
    // the car, then the bus.
    private val corners = FloatArray(VehicleSprites.SIZES.size * 16)

    init {
        var width = 0
        var height = 0
        for ((index, size) in VehicleSprites.SIZES.withIndex()) {
            val cell = ceil(VehicleSprites.width(size)).toInt()
            buses[index] = cell
            tops[index] = height
            width = maxOf(width, 2 * cell)
            for (bus in 0..1) {
                val left = bus * cell.toFloat()
                val top = tops[index].toFloat()
                val right = left + VehicleSprites.width(size).toFloat()
                val bottom = top + VehicleSprites.height(size).toFloat()
                floatArrayOf(left, top, right, top, right, bottom, left, bottom).copyInto(corners, (index * 2 + bus) * 8)
            }
            height += ceil(VehicleSprites.height(size)).toInt()
        }
        this.width = width
        this.height = height
    }

    // The corners of a sprite in the atlas, in the order of
    // VehiclePose.corners, as x and y from `at` in `out`.
    fun texture(out: FloatArray, at: Int, size: Int, bus: Boolean) {
        val from = (size * 2 + if (bus) 1 else 0) * 8
        corners.copyInto(out, at, from, from + 8)
    }
}

// The quads of one step's vehicles: their corners on the map and in the
// atlas, `call` vehicles at most at a time. The arrays grow with the
// traffic, up to one call's worth, and are kept, so a frame makes only a
// few small objects, and none for each vehicle.
class VehicleQuads(private val atlas: VehicleAtlas, private val call: Int = CALL) {
    // Draws the first `count` quads of the arrays.
    fun interface Draw {
        fun quads(corners: FloatArray, texture: FloatArray, count: Int)
    }

    private val pose = VehiclePose()
    private var corners = FloatArray(0)
    private var texture = FloatArray(0)

    // Place every vehicle whose point is inside `left`, `top`, `right` and
    // `bottom` on the map, with sprite `size`, and hand the quads to
    // `draw` each time a call's worth is full, and at the end.
    fun fill(
        positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float, size: Int,
        left: Float, top: Float, right: Float, bottom: Float, draw: Draw,
    ) {
        val quad = VehicleSprites.quad(zoom, size)
        val minX = quad.minX.toFloat()
        val minY = quad.minY.toFloat()
        val maxX = quad.maxX.toFloat()
        val maxY = quad.maxY.toFloat()
        var count = 0
        pose.each(positions, motion, blend, left, top, right, bottom) {
            if (count == call) {
                draw.quads(corners, texture, count)
                count = 0
            }
            if (count * 8 == corners.size) grow()
            pose.corners(corners, count * 8, minX, minY, maxX, maxY)
            atlas.texture(texture, count * 8, size, pose.isBus)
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
