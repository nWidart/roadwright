package com.playroadwright.game.roads

import com.playroadwright.game.Session
import com.playroadwright.game.roads.advanced.ParallelTool
import com.playroadwright.game.roads.advanced.PendingRoadEdit
import com.playroadwright.game.roads.advanced.RoadEditTool
import com.playroadwright.game.roads.advanced.RoadGrid
import com.playroadwright.game.roads.advanced.TrafficBrush
import com.playroadwright.game.roads.advanced.TrafficTool
import uniffi.roadwright_native.LayoutPreview
import uniffi.roadwright_native.RoadPin as RoadAnchor
import uniffi.roadwright_native.RoadPlan

// What the Swift road edit checks read from their session. Here the road
// edit tool, the parallel tool and the traffic tool each hold their own.
private val Session.editing: RoadEditTool? get() = tool as? RoadEditTool
internal val Session.roadPlan: RoadPlan? get() = editing?.plan
internal val Session.roadPin: RoadAnchor? get() = editing?.pin
internal val Session.pendingRoad: PendingRoadEdit? get() = editing?.pending
internal val Session.grid: RoadGrid get() = editing?.grid ?: RoadGrid()
internal val Session.roadHint: String get() = tool!!.hint!!.text
internal val Session.roadRefused: Boolean get() = editing?.refused == true
internal fun Session.confirmRoad() = editing?.confirm()
internal fun Session.clearEdits() = editing!!.clearStart()

internal val Session.brush: TrafficBrush get() = (tool as? TrafficTool)?.brush ?: TrafficBrush()
internal fun Session.clearTraffic() = (tool as? TrafficTool)?.clear()

private val Session.parallel: ParallelTool? get() = tool as? ParallelTool
internal val Session.layoutPreview: LayoutPreview? get() = parallel?.preview
internal val Session.canBuildLayout: Boolean get() = parallel?.canBuild == true
