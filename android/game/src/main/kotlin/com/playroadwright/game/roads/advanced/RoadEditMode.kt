package com.playroadwright.game.roads.advanced

import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.plans.words
import uniffi.roadwright_native.RoadEdit
import uniffi.roadwright_native.RoadPin as RoadAnchor
import uniffi.roadwright_native.RoadPlan

// What a road tool does to the map: draw new roads, or change the ones
// that are there. Ported from the iOS `RoadMode`, without the highway
// exits, entrances and roundabout slips, which come with the highway
// tools. `title` is the name the catalogue and the bar show.
enum class RoadEditMode(val title: String) {
    DRAW("Draw"),
    UPGRADE("Upgrade"),
    RESHAPE("Reshape"),
    GRID("Grid"),
    PARALLEL("Parallel"),
    PAINT("Paint bus lane"),
    REMOVE_LANE("Remove lane"),
    ADD_LANE("Add lane"),
    ADD_BUS("Add bus lane"),
    SMALL_BRUSH("Small brush"),
    LARGE_BRUSH("Large brush"),
    CLEAR_TRAFFIC("Clear traffic"),
    ;

    // The word on the button that confirms a previewed edit.
    val confirmation: String
        get() = when (this) {
            UPGRADE -> "Apply"
            REMOVE_LANE -> "Remove"
            SMALL_BRUSH, LARGE_BRUSH -> "Cut"
            else -> "Build"
        }

    val widening: Boolean get() = this == ADD_LANE || this == ADD_BUS
    val cutting: Boolean get() = this == SMALL_BRUSH || this == LARGE_BRUSH
    // The edit waits for the player to confirm it in the bar.
    val confirms: Boolean get() = cutting || this == REMOVE_LANE || widening
    // A tool of the catalogue's Tools tab, which needs no road card.
    val standalone: Boolean get() = confirms || this == PAINT || this == CLEAR_TRAFFIC
}

// The path of a stroke as x and y pairs: where it began and every point
// it passed, or only the point of a tap.
val Stroke.roadPath: List<Float>
    get() {
        val points = if (dragged) trace else emptyList()
        val path = ArrayList<Float>((points.size + 1) * 2)
        fun add(p: Point) {
            path.add(p.x.toFloat())
            path.add(p.y.toFloat())
        }
        add(if (dragged) origin else point)
        points.forEach(::add)
        return path
    }

// The edit a stroke asks Rust for in each mode. A small wobble must still
// count as a tap on a one-way street. `pin` is the kerb or the junction
// that an earlier tap chose.
fun Stroke.roadEdit(mode: RoadEditMode, pin: RoadAnchor?): RoadEdit {
    val x = point.x.toFloat()
    val y = point.y.toFloat()
    if (mode.cutting) return RoadEdit.Brush(roadPath, mode == RoadEditMode.LARGE_BRUSH)
    if (mode == RoadEditMode.REMOVE_LANE) return RoadEdit.RemoveLane(x, y)
    if (mode == RoadEditMode.UPGRADE) return RoadEdit.Upgrade(roadPath)
    if (mode == RoadEditMode.PAINT) return RoadEdit.Paint(roadPath)
    if (mode.widening) {
        val from = if (dragged) origin else point
        return RoadEdit.Lane(
            pin?.pickX ?: from.x.toFloat(), pin?.pickY ?: from.y.toFloat(), x, y, mode == RoadEditMode.ADD_BUS)
    }
    if (pin != null) return RoadEdit.Reshape(pin.pickX, pin.pickY, x, y)
    if (dragged) return RoadEdit.Reshape(origin.x.toFloat(), origin.y.toFloat(), x, y)
    return RoadEdit.Pick(x, y)
}

// What a plan says above the bar, with its price or refund.
val RoadPlan.editSummary: String
    get() {
        if (!allowed || roads.isEmpty()) return note
        finished?.let { return it.words }
        return (if (cost < 0) "$note · Refund $${-cost}" else "$note · $$cost") + upkeepNote(upkeep)
    }
