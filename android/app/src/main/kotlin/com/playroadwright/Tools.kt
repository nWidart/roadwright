package com.playroadwright

import com.playroadwright.areas.areas
import com.playroadwright.buildings.buildings
import com.playroadwright.junctions.junctions
import com.playroadwright.roads.advanced.roadEdits
import com.playroadwright.roads.clipboard.clipboard
import com.playroadwright.roads.highways.highways
import com.playroadwright.roads.roads
import com.playroadwright.transit.transport

// The tools of the game, those with a button in the order of the play
// bar. To add a tool, add its entry here. See "How to add a tool" in
// android/README.md. Like the iOS bar, the play bar has room for four
// buttons: Roads, Buildings, Junctions and Transport. Other tools come
// without a button and open from the road catalogue or the menu, as on
// iOS. The row scrolls if it ever holds more.
val tools: List<ToolEntry> = listOf(
    roads,
    buildings,
    junctions,
    transport,
    areas,
    roadEdits,
    highways,
    clipboard,
)
