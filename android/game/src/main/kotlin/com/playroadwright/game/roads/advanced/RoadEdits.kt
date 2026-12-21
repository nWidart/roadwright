package com.playroadwright.game.roads.advanced

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.EditError
import com.playroadwright.game.Session
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.ROAD_LAYOUTS_TAB
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.highways.RampTool
import com.playroadwright.game.roads.highways.RoundaboutSlipsTool
import com.playroadwright.game.roads.keepRoadOptions
import com.playroadwright.game.roads.roadCatalogueGroup
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.game.roads.street
import com.playroadwright.game.tools.Tool
import java.util.WeakHashMap
import uniffi.roadwright_native.RoadChoice
import uniffi.roadwright_native.Status

// A road tool that changes the map in one mode: the road edits, parallel
// roads and the traffic brush. The street tool draws in the Draw mode.
interface RoadModeTool : Tool {
    val mode: RoadEditMode
    // The kind of road an upgrade, a grid or a parallel road builds.
    val road: RoadChoice
}

// The spacing, block size and road the catalogue offers again, as the
// iOS session keeps them.
class RoadEditMemory : Session.Watcher {
    var parallelSpacing by mutableIntStateOf(60)
    var blockSize by mutableIntStateOf(64)
    // The road a road tool opened with last, in this town.
    var road by mutableStateOf<RoadChoice?>(null)

    // A town shows its first status after a load. As on iOS, another
    // town starts with no road chosen.
    override fun shown(previous: Status?, status: Status) {
        if (previous == null) road = null
    }

    companion object {
        val spacings = listOf(40, 60, 80, 120)
        val blocks = listOf(64, 92, 128)
    }
}

private val editMemories = WeakHashMap<Session, RoadEditMemory>()

val Session.roadEdits: RoadEditMemory
    get() = editMemories.getOrPut(this) { RoadEditMemory().also(::watch) }

// The mode of the open road tool, or null when none is open.
val Session.roadEditMode: RoadEditMode?
    get() = when (val open = tool) {
        is StreetTool -> RoadEditMode.DRAW
        is RoadModeTool -> open.mode
        else -> null
    }

// Open a road tool in this mode, with this road for the modes that build
// one. Draw opens the street tool. A road the town has not reached yet
// does nothing. Ported from the iOS `street(_:paired:mode:block:spacing:)`.
fun Session.editRoads(
    mode: RoadEditMode,
    choice: RoadChoice = StreetTool.roads[0],
    block: Int = 64,
    spacing: Int = 60,
    paired: Boolean = false,
) {
    val level = status?.level ?: return
    if (loading || choice.level > level) return
    if (mode == RoadEditMode.DRAW) return street(choice, paired)
    roadEdits.road = choice
    if (mode == RoadEditMode.GRID) roadEdits.blockSize = block
    if (mode == RoadEditMode.PARALLEL) roadEdits.parallelSpacing = spacing
    keepRoadOptions()
    open(
        when (mode) {
            RoadEditMode.PARALLEL -> ParallelTool(this, choice, spacing)
            RoadEditMode.CLEAR_TRAFFIC -> TrafficTool(this, choice)
            else -> RoadEditTool(this, choice, mode, block)
        })
}

// The road Reshape opens with: the road of the open tool, or the road a
// road tool used last, as the iOS `session.road`. Another town may not
// have reached that road yet.
fun Session.reshapeRoad(): RoadChoice = when (val open = tool) {
    is StreetTool -> open.road
    is RoadModeTool -> open.road
    else -> roadEdits.road?.takeIf { it.level <= (status?.level ?: 1u) } ?: StreetTool.roads[0]
}

// Rust edits and previews with the road the tool builds, one side at a
// time.
internal fun Session.selectEditedRoad(choice: RoadChoice) = enqueue {
    if (ask { it.selectRoad(choice.index, false) } != true) throw EditError()
}

// The road catalogue's tab for Tools.
const val ROAD_TOOLS_TAB = 3

// The tab the road catalogue may open on. The Tools and Layouts tabs are
// always open. A road tab with no road the town can build yet opens on
// Streets. Ported from the iOS `Session.openRoadGroup`.
fun openRoadGroup(group: Int, level: UInt): Int {
    if (group == ROAD_TOOLS_TAB || group == ROAD_TOOLS_TAB + 1) return group
    return if (StreetTool.roads.any { it.group.toInt() == group && it.level <= level }) group else 0
}

// The tab the road catalogue opens on, as the iOS catalogue picks it when
// it appears: the road's group while a road is drawn or changed, Highways
// for a ramp, Tools for a tool of that tab, Layouts for a layout, or the
// tab it showed last.
fun Session.roadEditGroup(): Int {
    val level = status?.level ?: 1u
    when (val open = tool) {
        is StreetTool -> return roadCatalogueGroup()
        is RampTool -> return 2
        is RoundaboutSlipsTool -> return ROAD_TOOLS_TAB
        is LayoutTool -> return ROAD_LAYOUTS_TAB
        is RoadModeTool -> {
            if (open.mode.standalone) return ROAD_TOOLS_TAB
            if (open.mode != RoadEditMode.RESHAPE) return openRoadGroup(open.road.group.toInt(), level)
        }
    }
    return openRoadGroup(roadMemory.group, level)
}
