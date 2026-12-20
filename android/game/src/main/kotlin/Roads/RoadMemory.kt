package com.playroadwright.game

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.WeakHashMap

// What the road tools keep while the player moves between them. The iOS
// session holds the road options, and the iOS views hold the catalogue's
// tab and its choice for divided highways.
class RoadMemory {
    var options by mutableStateOf(RoadOptions())
    // The road catalogue's tab.
    var group by mutableIntStateOf(0)
    // Whether a divided highway from the catalogue builds both ways.
    var bothWays by mutableStateOf(true)
}

private val memories = WeakHashMap<Session, RoadMemory>()

val Session.roadMemory: RoadMemory get() = memories.getOrPut(this, ::RoadMemory)

// The tab the road catalogue opens on: the group of the road being drawn,
// or the tab it showed last. A tab with no road the town can build yet
// opens on Streets. Ported from the iOS catalogue's onAppear.
fun Session.roadCatalogueGroup(): Int {
    val level = status?.level ?: 1u
    val group = (tool as? StreetTool)?.road?.group?.toInt() ?: roadMemory.group
    return if (StreetTool.roads.any { it.group.toInt() == group && it.level <= level }) group else 0
}

// Call before a road tool replaces the open tool. As on iOS, Done forgets
// the road options and any other tool keeps them without the pin. Done
// leaves no tool open, so a road tool opened from there starts afresh.
internal fun Session.keepRoadOptions() {
    val memory = roadMemory
    val reset = tool == null
    enqueue { memory.options = if (reset) RoadOptions() else memory.options.stop() }
}
