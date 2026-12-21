package com.playroadwright.game.buildings

import com.playroadwright.game.Session
import com.playroadwright.game.roads.RoadRemovalTool
import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget

// What the Swift checks read from their session, which holds every tool.
// Here the building tool holds its own.
private val Session.buildingTool: BuildingTool? get() = tool as? BuildingTool
internal val Session.buildingMode: BuildingTool.Mode? get() = buildingTool?.mode
internal val Session.site: BuildingSite? get() = buildingTool?.site
// The deck the bar reads for its name and hint.
internal val Session.choices: List<BuildingChoice> get() = deck.choices
// The building that the building tool or the bulldozer picked.
internal val Session.selection: BuildingTarget?
    get() = buildingTool?.selection ?: (tool as? RoadRemovalTool)?.selection
internal fun Session.removeSelected() {
    buildingTool?.removeSelected() ?: (tool as? RoadRemovalTool)?.removeSelected()
}
