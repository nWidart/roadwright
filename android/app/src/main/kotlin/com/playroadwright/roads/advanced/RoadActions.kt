package com.playroadwright.roads.advanced

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.caption
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.InspectedRoadAction
import com.playroadwright.game.roads.advanced.editRoad
import com.playroadwright.game.roads.advanced.townLevel
import com.playroadwright.ink
import com.playroadwright.inspection.cardBold
import com.playroadwright.inspection.cardText
import com.playroadwright.largeFont
import com.playroadwright.roads.RoadCard
import com.playroadwright.roads.roadTabs
import com.playroadwright.shared.Catalogue
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.towns.danger
import uniffi.roadwright_native.InspectedRoad

// The sheets of the screen, for the road card's Upgrade, which opens a
// catalogue of roads over the map.
val LocalRoadEditSheets = staticCompositionLocalOf<Sheets?> { null }

// What the card of an inspected road can do to it. Each opens a road tool
// at the tap: Add lane and Reshape pin the road, Remove lane and Upgrade
// preview the change for the bar to confirm, and Remove road selects it
// for the bulldozer. Ported from the iOS `RoadDetails`.
@Composable
fun RoadActions(inspection: Inspection) {
    val sheets = LocalRoadEditSheets.current
    val actions = listOf<Triple<String, Glyph, () -> Unit>>(
        Triple("Add lane", Glyph.ADD_LANE) { inspection.editRoad(InspectedRoadAction.AddLane) },
        Triple("Remove lane", Glyph.REMOVE_LANE) { inspection.editRoad(InspectedRoadAction.RemoveLane) },
        Triple("Upgrade", Glyph.UPGRADE_ROAD) {
            val road = inspection.inspector.detail?.frame?.road
            if (sheets != null && road != null) sheets.show("Upgrade") { RoadUpgrade(inspection, road, sheets::close) }
        },
        Triple("Reshape", Glyph.RESHAPE_ROAD) { inspection.editRoad(InspectedRoadAction.Reshape) },
        Triple("Remove road", Glyph.TRASH) { inspection.editRoad(InspectedRoadAction.Remove) },
    )
    // Two to a row, or one past the font size the bars stop at, so each
    // name reads whole.
    val perRow = if (largeFont()) 1 else 2
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (row in actions.chunked(perRow)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((title, glyph, action) in row) {
                    val colour = if (glyph == Glyph.TRASH) danger else ink
                    Row(
                        Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                            .background(ink.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
                            .clickable(role = Role.Button, onClick = action)
                            .semantics(mergeDescendants = true) {}.padding(horizontal = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        GlyphImage(glyph, size = 18.dp, colour = colour)
                        BasicText(title, style = cardBold.copy(color = colour))
                    }
                }
                if (row.size < perRow) Box(Modifier.weight(1f))
            }
        }
    }
}

// The roads the inspected road can become. A card previews the change on
// the map, and Apply confirms it there.
@Composable
private fun RoadUpgrade(inspection: Inspection, road: InspectedRoad, close: () -> Unit) {
    var group by rememberSaveable { mutableIntStateOf(0) }
    val level = inspection.townLevel
    Catalogue(
        title = "Upgrade",
        tabs = roadTabs,
        category = group,
        choose = { group = it },
        close = close,
        info = { BasicText(road.name, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1) },
        options = {
            BasicText("Choose a road to preview. Apply confirms the change.", Modifier.fillMaxWidth(), style = cardText)
        },
        footer = {
            BasicText(
                "Choose the same one-way road to reverse traffic.", Modifier.padding(bottom = 6.dp), style = caption)
        },
    ) {
        items(StreetTool.roads.filter { it.group.toInt() == group }, key = { it.index.toInt() }) { choice ->
            val locked = choice.level > level
            RoadCard(
                choice, paired = false, locked, selected = false,
                Modifier.clickable(!locked, role = Role.Button) {
                    inspection.editRoad(InspectedRoadAction.Upgrade(choice))
                    close()
                })
        }
    }
}
