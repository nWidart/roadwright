package com.playroadwright.map

import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PathEffect
import android.graphics.Shader
import com.playroadwright.game.scenery.LineArt
import uniffi.roadwright_native.Coat
import uniffi.roadwright_native.CoatKind
import uniffi.roadwright_native.Texture
import kotlin.math.hypot

// One coat of paint, ready to draw. A coat with no width is filled. Two
// threads may draw the same coat, each with a painter of its own.
internal class MapCoat(
    val paths: CellPaths,
    val colour: Int?,
    val alpha: Float = 1f,
    val width: Float = 0f,
    val cap: Paint.Cap = Paint.Cap.BUTT,
    val join: Paint.Join = Paint.Join.ROUND,
    val dash: PathEffect? = null,
    val blend: Shader? = null,
    val texture: Texture? = null,
    val angle: Float = 0f,
    // Triangles that each have a colour of their own, as in CoatKind.
    val triangles: FloatArray? = null,
    // Leave it out when the map shows fewer pixels for each metre.
    val from: Float = 0f,
)

// The coats that Rust gives, in the order to lay them. Each fills its paths
// when a picture first needs it. `pieces`: the lines
// with square ends go on in one another.
internal fun List<Coat>.coats(pieces: Boolean = false, from: (Coat) -> Float = { 0f }): List<MapCoat> = map { coat ->
    val shapes = coat.shapes
    // A town has very many of these. Most pictures leave some coats out.
    val paths = CellPaths {
        when (coat.kind) {
            CoatKind.DOTS -> for (i in 0..shapes.size - 3 step 3) disc(shapes[i], shapes[i + 1], shapes[i + 2])
            CoatKind.TRIANGLES -> {}
            else -> {
                var at = 0
                while (at < shapes.size) {
                    val count = shapes[at].toInt()
                    if (pieces && coat.kind == CoatKind.LINE && !coat.roundEnds) {
                        line(overlapping(shapes, at + 1, count, OVERLAP), 0, count)
                    } else {
                        line(shapes, at + 1, count, closed = coat.kind == CoatKind.FILL)
                    }
                    at += 1 + 2 * count
                }
            }
        }
    }
    MapCoat(
        paths, coat.colour?.toInt(), coat.alpha, if (coat.kind == CoatKind.LINE) coat.width else 0f,
        if (coat.roundEnds) Paint.Cap.ROUND else Paint.Cap.BUTT,
        texture = coat.texture, angle = coat.angle, triangles = shapes.takeIf { coat.kind == CoatKind.TRIANGLES }, from = from(coat))
}

// The surfaces of the raised roads, laid out as `RaisedDeck.surfaces`.
internal fun raisedCoats(values: FloatArray): List<MapCoat> {
    val coats = mutableListOf<MapCoat>()
    var at = 0
    while (at < values.size) {
        val count = values[at].toInt()
        val width = values[at + 1]
        val start = values[at + 2].toInt()
        val end = values[at + 3].toInt()
        // Most of them go on where the last one of the same look stopped.
        val last = coats.lastOrNull()?.takeIf { start == end && it.blend == null && it.colour == start && it.width == width }
        val coat = last ?: MapCoat(
            CellPaths(), start, width = width,
            blend = if (start == end) null else {
                blend(values[at + 5], values[at + 6], values[at + 7], values[at + 8], paint(start), paint(end))
            }).also(coats::add)
        coat.paths.line(overlapping(values, at + 9, count, SURFACE_OVERLAP), 0, count)
        at += 9 + 2 * count
    }
    return coats
}

// The line with both ends a little longer, so that the ground cannot shine
// through between two pieces of a road.
private fun overlapping(values: FloatArray, from: Int, count: Int, by: Float): FloatArray {
    val line = values.copyOfRange(from, from + 2 * count)
    if (count < 2) return line
    fun longer(end: Int, before: Int) {
        val dx = line[end] - line[before]
        val dy = line[end + 1] - line[before + 1]
        val length = hypot(dx, dy)
        if (length == 0f) return
        line[end] += dx / length * by
        line[end + 1] += dy / length * by
    }
    longer(0, 2)
    longer(2 * count - 2, 2 * count - 4)
    return line
}

// In metres. The road reaches past the dark deck under it.
private const val OVERLAP = 0.2f
private const val SURFACE_OVERLAP = 0.3f

// Road paint that runs from one colour into another.
internal fun blend(x: Float, y: Float, u: Float, v: Float, from: Int, to: Int): Shader =
    LinearGradient(x, y, u, v, from, to, Shader.TileMode.CLAMP)

// The painted lines of the roads. `values` gives for each its count of
// points, its kind, the speed of its road in metres a second, and then x
// and y for each point. Broad shading comes before the lines.
// `pieces` as in coats.
internal fun markingCoats(values: FloatArray, lines: List<LineArt>, pieces: Boolean = false, light: (Float) -> Boolean): List<MapCoat> {
    val places = HashMap<Pair<Int, Boolean>, Int>()
    lines.forEachIndexed { i, line -> places[line.kind to line.light] = i }
    val paths = List(lines.size) { CellPaths() }
    val dark = HashMap<Float, Boolean>()
    var at = 0
    while (at < values.size) {
        val count = values[at].toInt()
        val white = dark.getOrPut(values[at + 2]) { light(values[at + 2]) }
        places[values[at + 1].toInt() to white]?.let {
            // A longer line would move its dashes.
            if (pieces && lines[it].dash == null) paths[it].line(overlapping(values, at + 3, count, SURFACE_OVERLAP), 0, count)
            else paths[it].line(values, at + 3, count)
        }
        at += 3 + 2 * count
    }
    return lines.mapIndexedNotNull { i, line ->
        if (paths[i].isEmpty) return@mapIndexedNotNull null
        // A dash starts with what is left out, `start` metres of it.
        val dash = line.dash?.let { (on, off) -> DashPathEffect(floatArrayOf(on, off), on + off - line.start) }
        MapCoat(
            paths[i], line.colour, line.alpha, line.width, cap(line.cap), join(line.join), dash,
            // Under half a pixel a line is only a haze.
            from = 0.5f / line.width)
    }
}

internal fun cap(name: String) = when (name) {
    "round" -> Paint.Cap.ROUND
    "square" -> Paint.Cap.SQUARE
    else -> Paint.Cap.BUTT
}

internal fun join(name: String) = when (name) {
    "round" -> Paint.Join.ROUND
    "bevel" -> Paint.Join.BEVEL
    else -> Paint.Join.MITER
}
