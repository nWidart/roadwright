package com.playroadwright.game.roads.advanced

import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.RoadRemovalTool
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.removeRoads
import uniffi.roadwright_native.RoadChoice

// What the card of an inspected road offers. Ported from the iOS
// `InspectedRoadAction`.
sealed interface InspectedRoadAction {
    data object AddLane : InspectedRoadAction
    data object RemoveLane : InspectedRoadAction
    data object Reshape : InspectedRoadAction
    data class Upgrade(val choice: RoadChoice) : InspectedRoadAction
    data object Remove : InspectedRoadAction
}

// Open the road tool for the inspected road, starting where the player
// tapped it. A card can outlive a queued map change, so recheck the
// segment before offering a removal, pin or upgrade. Opening a tool never
// commits an edit. Ported from the iOS `editInspectedRoad`.
fun Inspection.editRoad(action: InspectedRoadAction) {
    if (session.loading || session.tool != null) return
    val road = inspector.detail?.frame?.road ?: return
    val point = inspector.pickedPoint ?: return
    val stroke = Stroke(point, session.camera?.zoom ?: 1.0)
    val reach = stroke.reach
    val mode = when (action) {
        InspectedRoadAction.Remove -> null
        is InspectedRoadAction.Upgrade -> RoadEditMode.UPGRADE
        InspectedRoadAction.RemoveLane -> RoadEditMode.REMOVE_LANE
        InspectedRoadAction.AddLane -> RoadEditMode.ADD_LANE
        InspectedRoadAction.Reshape -> RoadEditMode.RESHAPE
    }
    if (mode == null) {
        session.removeRoads()
    } else {
        // A road the town has not reached yet opens nothing.
        session.editRoads(mode, (action as? InspectedRoadAction.Upgrade)?.choice ?: StreetTool.roads[0])
    }
    val tool = session.tool ?: return
    val edit = mode?.let { stroke.roadEdit(it, null) }
    val request = session.generation
    session.enqueue {
        val segment = session.ask { it.roadRemoval(point.x.toFloat(), point.y.toFloat(), reach) }
        if (request != session.generation) return@enqueue
        if (segment?.road != road.road) {
            session.notice = "Road changed. Select it again."
            return@enqueue
        }
        if (edit == null) {
            (tool as? RoadRemovalTool)?.removal = segment
            return@enqueue
        }
        val plan = session.ask { it.changeRoad(edit, reach, false) }
        if (request != session.generation) return@enqueue
        if (plan == null || !plan.allowed) {
            session.notice = plan?.note ?: "Choose a road"
            return@enqueue
        }
        val editing = tool as? RoadEditTool ?: return@enqueue
        if (mode == RoadEditMode.UPGRADE || mode == RoadEditMode.REMOVE_LANE) {
            editing.plan = plan
            editing.pending = PendingRoadEdit(edit, reach)
        } else {
            editing.pin = plan.anchor
        }
    }
}

// The city level, for the road card's choice of upgrades.
val Inspection.townLevel: UInt get() = session.status?.level ?: 1u
