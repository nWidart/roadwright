package com.playroadwright.game

import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget

// What the Swift checks read from their session, which holds every tool.
// Here the building tool holds its own.
private val Session.buildingTool: BuildingTool? get() = tool as? BuildingTool
internal val Session.buildingMode: BuildingTool.Mode? get() = buildingTool?.mode
internal val Session.site: BuildingSite? get() = buildingTool?.site
// The catalogue the bar reads for its name and hint.
internal val Session.choices: List<BuildingChoice> get() = buildingTool!!.choices
internal val Session.selection: BuildingTarget? get() = buildingTool?.selection
internal fun Session.removeSelected() = buildingTool!!.removeSelected()
