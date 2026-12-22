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

// The coats that Rust gives, in the order to lay them.
internal fun List<Coat>.coats(from: (Coat) -> Float = { 0f }): List<MapCoat> = map { coat ->
    val shapes = coat.shapes
    val paths = CellPaths()
    when (coat.kind) {
        CoatKind.DOTS -> for (i in 0..shapes.size - 3 step 3) paths.disc(shapes[i], shapes[i + 1], shapes[i + 2])
        CoatKind.TRIANGLES -> {}
        else -> {
            var at = 0
            while (at < shapes.size) {
                val count = shapes[at].toInt()
                paths.line(shapes, at + 1, count, closed = coat.kind == CoatKind.FILL)
                at += 1 + 2 * count
            }
        }
    }
    MapCoat(
        paths, coat.colour?.toInt(), coat.alpha, if (coat.kind == CoatKind.LINE) coat.width else 0f,
        if (coat.roundEnds) Paint.Cap.ROUND else Paint.Cap.BUTT,
        blend = coat.blend?.let {
            blend(it.fromX, it.fromY, it.toX, it.toY, paint(coat.colour!!.toInt()), paint(it.colour.toInt()))
        },
        texture = coat.texture, angle = coat.angle, triangles = shapes.takeIf { coat.kind == CoatKind.TRIANGLES }, from = from(coat))
}

// Road paint that runs from one colour into another.
internal fun blend(x: Float, y: Float, u: Float, v: Float, from: Int, to: Int): Shader =
    LinearGradient(x, y, u, v, from, to, Shader.TileMode.CLAMP)

// The painted lines of the roads. `values` gives for each its count of
// points, its kind, the speed of its road in metres a second, and then x
// and y for each point. Broad shading comes before the lines.
internal fun markingCoats(values: FloatArray, lines: List<LineArt>, light: (Float) -> Boolean): List<MapCoat> {
    val places = HashMap<Pair<Int, Boolean>, Int>()
    lines.forEachIndexed { i, line -> places[line.kind to line.light] = i }
    val paths = List(lines.size) { CellPaths() }
    val dark = HashMap<Float, Boolean>()
    var at = 0
    while (at < values.size) {
        val count = values[at].toInt()
        val white = dark.getOrPut(values[at + 2]) { light(values[at + 2]) }
        places[values[at + 1].toInt() to white]?.let { paths[it].line(values, at + 3, count) }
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
