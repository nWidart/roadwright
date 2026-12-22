package com.playroadwright.map

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import com.playroadwright.game.map.Bounds
import kotlin.math.floor

// Many shapes of one paint, in squares of the map, so that a picture of
// one street need not walk through the whole town. A shape stays whole in
// the square where it starts. Fill it before another thread draws it, or
// give `fill`, which fills it when something first needs it.
internal class CellPaths(fill: (CellPaths.() -> Unit)? = null) {
    private class Cell {
        val path = Path()
        var left = Float.MAX_VALUE
        var top = Float.MAX_VALUE
        var right = -Float.MAX_VALUE
        var bottom = -Float.MAX_VALUE

        fun reach(x: Float, y: Float, r: Float) {
            left = minOf(left, x - r)
            top = minOf(top, y - r)
            right = maxOf(right, x + r)
            bottom = maxOf(bottom, y + r)
        }
    }

    private val cells = HashMap<Long, Cell>()
    private val filled = lazy { fill?.invoke(this) }
    val isEmpty: Boolean get() = laid().isEmpty()

    // Fill it now, on this thread.
    fun lay() = filled.value

    private fun laid(): HashMap<Long, Cell> {
        lay()
        return cells
    }

    // Everything in here, without the width of a line. Null when empty.
    val bounds: Bounds?
        get() {
            if (isEmpty) return null
            val all = laid().values
            return Bounds(
                all.minOf { it.left }.toDouble(), all.minOf { it.top }.toDouble(), all.maxOf { it.right }.toDouble(),
                all.maxOf { it.bottom }.toDouble())
        }

    private fun cell(x: Float, y: Float): Cell {
        val column = floor(x / SIDE).toLong()
        val row = floor(y / SIDE).toLong()
        return cells.getOrPut(column shl 32 or (row and 0xffffffffL)) { Cell() }
    }

    // A line through `count` points, x and y from `from` in `points`, or
    // the outline around them when `closed`.
    fun line(points: FloatArray, from: Int, count: Int, closed: Boolean = false) {
        if (count == 0) return
        val cell = cell(points[from], points[from + 1])
        for (i in 0 until count) {
            val x = points[from + 2 * i]
            val y = points[from + 2 * i + 1]
            if (i == 0) cell.path.moveTo(x, y) else cell.path.lineTo(x, y)
            cell.reach(x, y, 0f)
        }
        if (closed) cell.path.close()
    }

    fun disc(x: Float, y: Float, r: Float) {
        val cell = cell(x, y)
        cell.path.addCircle(x, y, r, Path.Direction.CW)
        cell.reach(x, y, r)
    }

    // Draw what comes within `reach` of the visible part. See-through
    // paint goes on all at once, or shapes from two squares that overlap
    // would be darker there. They are joined in `joined`.
    fun draw(canvas: Canvas, visible: Bounds, reach: Float, paint: Paint, joined: Path) {
        val once = paint.alpha < 255
        var only: Path? = null
        joined.rewind()
        for (cell in laid().values) {
            if (cell.right + reach < visible.minX || cell.left - reach > visible.maxX) continue
            if (cell.bottom + reach < visible.minY || cell.top - reach > visible.maxY) continue
            if (!once) {
                canvas.drawPath(cell.path, paint)
            } else if (only == null) {
                // Most often the only one, so do not copy it yet.
                only = cell.path
            } else {
                if (joined.isEmpty) joined.addPath(only)
                joined.addPath(cell.path)
            }
        }
        if (only != null) canvas.drawPath(if (joined.isEmpty) only else joined, paint)
    }

    private companion object {
        const val SIDE = 160f
    }
}
