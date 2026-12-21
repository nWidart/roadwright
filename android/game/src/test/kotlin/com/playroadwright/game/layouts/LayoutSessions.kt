package com.playroadwright.game.layouts

import com.playroadwright.game.Session
import com.playroadwright.game.junctions.JunctionTool
import uniffi.roadwright_native.LayoutPreview

// What the Swift layout checks read from their session. Here the layout
// tool holds its own.
private val Session.layoutTool: LayoutTool? get() = tool as? LayoutTool
internal val Session.layoutDraft: LayoutPreview? get() = layoutTool?.preview
internal val Session.layoutCanBuild: Boolean get() = layoutTool?.canBuild == true
internal val Session.layoutSite: LayoutSite? get() = layoutTool?.site
internal val Session.interchangeHint: String get() = layoutTool!!.interchangeHint(layoutDraft!!)
internal val Session.junctionPanel get() = (tool as? JunctionTool)?.panel
