package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min

// One town or district while the player paints it. It holds Compose
// state, so the planner's map and bars follow it. Ported from the iOS
// AreaDraft.
class AreaDraft(report: AreaReport, parent: Long, existing: MapArea? = null) {
    enum class Mode(val title: String) { PAINT("Paint"), ERASE("Erase"), PAN("Pan") }

    // The radius of the brush in metres. Box paints a rectangle instead.
    enum class Brush(val radius: Int) {
        SMALL(50), MEDIUM(150), LARGE(300), BOX(0);

        val title: String get() = if (this == BOX) "Box" else "${radius * 2} m"
    }

    var area by mutableStateOf(existing ?: newArea(report, parent))
    var mode by mutableStateOf(Mode.PAINT)
    var brush by mutableStateOf(if (parent == 0L) Brush.MEDIUM else Brush.SMALL)
    private val parentArea: MapArea? = report.areas.firstOrNull { it.id == parent }
    // Other towns, neighbouring districts and the districts of this town.
    private val protected: Set<AreaCell> = report.areas
        .filter { it.id != area.id && (it.parent == parent || it.parent == area.id) }
        .flatMapTo(HashSet()) { it.cells }
    private var history by mutableStateOf(emptyList<Set<AreaCell>>())
    // The cells before the stroke in progress.
    private var before by mutableStateOf<Set<AreaCell>?>(null)
    private var origin = Point(0.0, 0.0)
    // Where the finger is while it paints.
    var cursor by mutableStateOf<Point?>(null)
        private set
    var warning by mutableStateOf<String?>(null)
        private set
    val canUndo: Boolean get() = before == null && history.isNotEmpty()

    // The plan with this area saved, or with it and its districts removed.
    fun plan(report: AreaReport, removing: Boolean = false): AreaEdit {
        if (removing) return AreaEdit(report, report.areas.filter { it.id != area.id && it.parent != area.id })
        val updated = area.copy(name = area.name.trim())
        val index = report.areas.indexOfFirst { it.id == area.id }
        val plan = if (index < 0) report.areas + updated else report.areas.toMutableList().also { it[index] = updated }
        return AreaEdit(report, plan)
    }

    val hint: String
        get() {
            if (mode == Mode.PAN) return "Drag to pan · Pinch to zoom"
            warning?.let { return it }
            val cursor = cursor
            if (brush == Brush.BOX && cursor != null) {
                val a = areaCell(origin)
                val b = areaCell(cursor)
                return "${(abs(a.x - b.x) + 1) * 25} × ${(abs(a.y - b.y) + 1) * 25} m"
            }
            if (mode == Mode.ERASE) return "Erase inside the border · Districts are protected"
            parentArea?.let { return "Paint inside ${it.name}" }
            return if (brush == Brush.BOX) "Drag between opposite corners" else "Other towns and districts are protected"
        }

    fun begin(p: Point) {
        before = area.cells
        origin = p
        cursor = p
        warning = null
        move(p)
    }

    fun move(p: Point) {
        val cursor = cursor ?: return
        val before = before ?: return
        if (warning != null) return
        // A box changes only when the finger reaches another cell.
        if (brush == Brush.BOX && p !== cursor && areaCell(p) == areaCell(cursor)) return
        val start = if (brush == Brush.BOX) origin else cursor
        val r = brush.radius.toDouble()
        val low = areaCell(Point(min(start.x, p.x) - r, min(start.y, p.y) - r))
        val high = areaCell(Point(max(start.x, p.x) + r, max(start.y, p.y) + r))
        if ((high.x - low.x + 1).toLong() * (high.y - low.y + 1) > 150_000) {
            warning = "Zoom in or paint a smaller area."
            area = area.copy(cells = before)
            return
        }
        val cells = (if (brush == Brush.BOX) before else area.cells).toHashSet()
        this.cursor = p
        // Sweep between touch samples so quick drags leave no holes.
        val dx = p.x - start.x
        val dy = p.y - start.y
        val lengthSquared = max(Math.ulp(1.0), dx * dx + dy * dy)
        for (x in low.x..high.x) {
            for (y in low.y..high.y) {
                val cell = AreaCell(x, y)
                if (cell in protected || parentArea?.cells?.contains(cell) == false) continue
                if (r > 0) {
                    val u = (x + 0.5) * AREA_CELL_METRES - start.x
                    val v = (y + 0.5) * AREA_CELL_METRES - start.y
                    val t = ((u * dx + v * dy) / lengthSquared).coerceIn(0.0, 1.0)
                    if (hypot(u - t * dx, v - t * dy) > r) continue
                }
                if (mode == Mode.ERASE) cells.remove(cell) else cells.add(cell)
            }
        }
        area = area.copy(cells = cells)
    }

    fun finish(cancelled: Boolean = false) {
        val before = before ?: return
        if (cancelled) {
            area = area.copy(cells = before)
        } else if (area.cells.size != before.size) {
            history = (history + listOf(before)).takeLast(20)
        } else if (warning == null && area.cells.isEmpty() && mode == Mode.PAINT) {
            warning = if (parentArea == null) "Paint outside other towns." else "Paint inside this town, outside other districts."
        }
        cursor = null
        this.before = null
    }

    fun undo() {
        if (!canUndo) return
        area = area.copy(cells = history.last())
        history = history.dropLast(1)
        warning = null
    }

    private companion object {
        // A new area, named after the first free number of its kind.
        fun newArea(report: AreaReport, parent: Long): MapArea {
            val kind = if (parent == 0L) "Town" else "District"
            var number = 1
            while (report.areas.any { it.name.lowercase() == "$kind $number".lowercase() }) number += 1
            var next = (report.areas.maxOfOrNull { it.id } ?: 0) + 1
            if (next > UInt.MAX_VALUE.toLong()) {
                next = 1
                while (report.areas.any { it.id == next }) next += 1
            }
            return MapArea(next, parent, "$kind $number")
        }
    }
}
