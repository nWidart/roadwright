package com.playroadwright.game.roads.highways

import com.playroadwright.game.Session
import uniffi.roadwright_native.StreetPreview

// What the Swift highway checks read from their session. Here the ramp
// tool holds its own.
private val Session.rampTool: RampTool? get() = tool as? RampTool
internal val Session.rampSite: RampSite? get() = rampTool?.site
internal val Session.rampProblem: String? get() = rampTool?.problem
internal val Session.rampCanBuild: Boolean get() = rampTool?.canBuild == true
internal val Session.rampPreview: StreetPreview? get() = rampTool?.preview
internal val Session.rampHint: String get() = rampTool?.hint?.text.orEmpty()
