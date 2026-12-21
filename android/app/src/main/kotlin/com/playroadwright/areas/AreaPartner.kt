package com.playroadwright.areas

import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import com.playroadwright.ToolEntry
import com.playroadwright.ToolPartner
import com.playroadwright.game.Session
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.shared.Sheets

// The planner covers the play map with a screen of its own, AreaCover, so
// it draws nothing over the map and puts nothing in the tool bar.
private object AreaPartner : ToolPartner {
    override val lensRoom: Double? get() = null

    @Composable
    override fun RowScope.Actions(session: Session, sheets: Sheets) {}
}

// Towns & districts opens from the menu, as on iOS, so it has no button.
val areas = ToolEntry(partner = { if (it is AreaPlanner) AreaPartner else null })
