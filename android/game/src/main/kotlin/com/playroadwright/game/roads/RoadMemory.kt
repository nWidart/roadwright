package com.playroadwright.game.roads

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import java.util.WeakHashMap

// What the road tools keep while the player moves between them. The iOS
// session holds the road options, and the iOS views hold the catalogue's
// tab and its choice for divided highways.
// It holds no session: the weak map below keeps it for its session, and
// would keep the session for ever if it did.
class RoadMemory internal constructor() : Session.Watcher {
    var options by mutableStateOf(RoadOptions())
    // The road catalogue's tab.
    var group by mutableIntStateOf(0)
    // Whether a divided highway from the catalogue builds both ways.
    var bothWays by mutableStateOf(true)

    // As on iOS, Done forgets the road options, whichever tool was open.
    override fun closed() {
        options = RoadOptions()
    }
}

private val memories = WeakHashMap<Session, RoadMemory>()

val Session.roadMemory: RoadMemory
    get() = memories.getOrPut(this) { RoadMemory().also(::watch) }

// The tab the road catalogue opens on: the group of the road being drawn,
// or the tab it showed last. A tab with no road the town can build yet
// opens on Streets. Ported from the iOS catalogue's onAppear.
fun Session.roadCatalogueGroup(): Int {
    val level = status?.level ?: 1u
    val group = (tool as? StreetTool)?.road?.group?.toInt() ?: roadMemory.group
    return if (StreetTool.roads.any { it.group.toInt() == group && it.level <= level }) group else 0
}

// Call before a road tool replaces the open tool. As on iOS, it keeps the
// road options without the pin.
internal fun Session.keepRoadOptions() {
    val memory = roadMemory
    enqueue { memory.options = memory.options.stop() }
}
