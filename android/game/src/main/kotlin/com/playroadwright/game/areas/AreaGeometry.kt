package com.playroadwright.game.areas

import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point

// The outline of an area, in metres. Adjacent cells join into strips, and
// only the edges with no neighbour get a stroke. The app turns these into
// paths. Ported from the iOS AreaBorder.
class AreaBorder(area: MapArea) {
    // Rows of cells, each as one rectangle.
    val fill: List<Bounds>
    // The exposed edges, four numbers each: from x, y to x, y.
    val edge: FloatArray
    val pin: TownPin

    init {
        val cells = area.cells
        val strips = mutableListOf<Bounds>()
        val lines = ArrayList<Float>()
        fun line(x0: Double, y0: Double, x1: Double, y1: Double) {
            lines += x0.toFloat()
            lines += y0.toFloat()
            lines += x1.toFloat()
            lines += y1.toFloat()
        }
        var sumX = 0.0
        var sumY = 0.0
        for (cell in cells) {
            val x = cell.x * AREA_CELL_METRES
            val y = cell.y * AREA_CELL_METRES
            val right = x + AREA_CELL_METRES
            val bottom = y + AREA_CELL_METRES
            sumX += (x + right) / 2
            sumY += (y + bottom) / 2
            if (AreaCell(cell.x - 1, cell.y) !in cells) {
                var end = cell.x + 1
                while (AreaCell(end, cell.y) in cells) end += 1
                strips += Bounds(x, y, x + (end - cell.x) * AREA_CELL_METRES, bottom)
                line(x, y, x, bottom)
            }
            if (AreaCell(cell.x + 1, cell.y) !in cells) line(right, y, right, bottom)
            for (dy in intArrayOf(-1, 1)) {
                if (AreaCell(cell.x, cell.y + dy) in cells) continue
                val side = if (dy == -1) y else bottom
                line(x, side, right, side)
            }
        }
        fill = strips
        edge = lines.toFloatArray()
        val n = maxOf(1, cells.size)
        pin = TownPin(area.id, area.name, sumX / n, sumY / n)
    }

    // The box around the area. Empty for an area with no cells.
    val bounds: Bounds get() = fill.fold(Bounds.EMPTY) { all, strip -> all.union(strip) ?: all }

    fun contains(point: Point) = fill.any { it.contains(point) }
}

// Labels stay upright and never overlap. Crowded pins keep their dots
// until the player zooms in. Ported from the iOS AreaLabels, in points.
class AreaLabels(val bounds: Bounds, dots: List<Point>) {
    private val used = dots.mapTo(mutableListOf()) { Bounds.around(it.x, it.y, 6.0) }

    // Where a label of this width goes, above the dot or below it. Null
    // when neither place is free.
    fun place(at: Point, width: Double): Bounds? {
        if (!bounds.contains(at)) return null
        val x = maxOf(bounds.minX + 4, minOf(bounds.maxX - width - 4, at.x - width / 2))
        for (y in doubleArrayOf(at.y - 36, at.y + 10)) {
            val frame = Bounds.of(x, y, width, 26.0)
            if (bounds.contains(frame) && used.none { it.intersection(frame) != null }) {
                used += frame.inset(-4.0, -2.0)
                return frame
            }
        }
        return null
    }
}

