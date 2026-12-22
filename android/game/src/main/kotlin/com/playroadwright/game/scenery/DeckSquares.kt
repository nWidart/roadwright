package com.playroadwright.game.scenery

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.MapImageRegion
import kotlin.math.floor
import uniffi.roadwright_native.Coat
import uniffi.roadwright_native.CoatKind

// One square of a picture of the raised roads: where it starts in the
// picture and its size, in pixels, and the ground it shows. The last ones of
// a row or a column are smaller, as they end with the picture.
class DeckSquare(val x: Int, val y: Int, val width: Int, val height: Int, val world: Bounds)

// The squares of a picture, `side` pixels wide, that have some of these
// coats in them. The raised roads of a town cover little of a picture, and
// every square that is left out saves its memory.
//
// It may give a square that a coat only comes close to, but never misses
// one that it reaches.
fun deckSquares(coats: List<Coat>, region: MapImageRegion, side: Int): List<DeckSquare> {
    val columns = (region.width + side - 1) / side
    val rows = (region.height + side - 1) / side
    val world = region.world
    val wide = side * world.width / region.width
    val high = side * world.height / region.height
    val full = BooleanArray(columns * rows)

    // Mark the squares that the line from `ax`, `ay` to `bx`, `by` comes
    // within `reach` metres of.
    fun mark(ax: Double, ay: Double, bx: Double, by: Double, reach: Double) {
        fun column(x: Double) = floor((x - world.minX) / wide).toInt()
        fun row(y: Double) = floor((y - world.minY) / high).toInt()
        for (row in maxOf(0, row(minOf(ay, by) - reach))..minOf(rows - 1, row(maxOf(ay, by) + reach))) {
            for (column in maxOf(0, column(minOf(ax, bx) - reach))..minOf(columns - 1, column(maxOf(ax, bx) + reach))) {
                val at = row * columns + column
                if (full[at]) continue
                val left = world.minX + column * wide - reach
                val top = world.minY + row * high - reach
                full[at] = crosses(ax, ay, bx, by, left, top, left + wide + 2 * reach, top + high + 2 * reach)
            }
        }
    }

    for (coat in coats) {
        val shapes = coat.shapes
        when (coat.kind) {
            CoatKind.DOTS -> for (i in 0..shapes.size - 3 step 3) {
                val (x, y) = shapes[i].toDouble() to shapes[i + 1].toDouble()
                mark(x, y, x, y, shapes[i + 2] + SLACK)
            }
            CoatKind.LINE, CoatKind.FILL -> {
                val reach = coat.width / 2.0 + SLACK
                var at = 0
                while (at < shapes.size) {
                    val count = shapes[at].toInt()
                    val from = at + 1
                    at = from + 2 * count
                    if (count == 0) continue
                    if (coat.kind == CoatKind.LINE) {
                        for (i in from..maxOf(from, at - 4) step 2) {
                            val next = minOf(i + 2, at - 2)
                            mark(
                                shapes[i].toDouble(), shapes[i + 1].toDouble(), shapes[next].toDouble(), shapes[next + 1].toDouble(),
                                reach)
                        }
                        continue
                    }
                    // Fills are small: the box around one is close enough.
                    val xs = (from until at step 2).map { shapes[it].toDouble() }
                    val ys = (from until at step 2).map { shapes[it + 1].toDouble() }
                    val box = Bounds(xs.min(), ys.min(), xs.max(), ys.max())
                    val half = minOf(box.width, box.height) / 2
                    if (box.width > box.height) {
                        mark(box.minX + half, box.midY, box.maxX - half, box.midY, half + SLACK)
                    } else {
                        mark(box.midX, box.minY + half, box.midX, box.maxY - half, half + SLACK)
                    }
                }
            }
            // No raised road has any.
            CoatKind.TRIANGLES -> {}
        }
    }
    return full.indices.filter { full[it] }.map {
        val x = it % columns * side
        val y = it / columns * side
        val width = minOf(side, region.width - x)
        val height = minOf(side, region.height - y)
        val left = world.minX + it % columns * wide
        val top = world.minY + it / columns * high
        DeckSquare(
            x, y, width, height, Bounds(left, top, left + width * wide / side, top + height * high / side))
    }
}

// The line from `ax`, `ay` to `bx`, `by` has a point inside this box.
private fun crosses(
    ax: Double, ay: Double, bx: Double, by: Double, left: Double, top: Double, right: Double, bottom: Double,
): Boolean {
    var from = 0.0
    var to = 1.0
    // The share of the line on the right side of one edge of the box.
    fun cut(start: Double, step: Double, low: Double, high: Double): Boolean {
        if (step == 0.0) return start in low..high
        val a = (low - start) / step
        val b = (high - start) / step
        from = maxOf(from, minOf(a, b))
        to = minOf(to, maxOf(a, b))
        return from <= to
    }
    return cut(ax, bx - ax, left, right) && cut(ay, by - ay, top, bottom)
}

// The pieces of a road are drawn a little longer than they are, and a line
// a little wider than it is where it meets a pixel. In metres.
private const val SLACK = 1.0
