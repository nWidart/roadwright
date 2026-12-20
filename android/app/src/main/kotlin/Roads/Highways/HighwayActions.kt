package com.playroadwright

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Inspection
import com.playroadwright.game.Point
import com.playroadwright.game.RampMode
import com.playroadwright.game.RampTool
import com.playroadwright.game.ROAD_LAYOUTS_TAB
import com.playroadwright.game.RoundaboutSlipsTool
import com.playroadwright.game.Session
import com.playroadwright.game.beginRamp
import com.playroadwright.game.layoutMemory
import com.playroadwright.game.rampsOpen
import com.playroadwright.game.roadMemory
import com.playroadwright.game.roundaboutSlips
import com.playroadwright.game.showsRamps
import com.playroadwright.game.street

private val RampMode.glyph: Glyph get() = if (this == RampMode.EXIT) Glyph.HIGHWAY_EXIT else Glyph.HIGHWAY_ENTRANCE
private val RampMode.detail: String get() = if (this == RampMode.EXIT) "Leave the highway" else "Join the highway"

// The Add exit and Add entrance cards of the road catalogue's Tools tab.
// They show once the town has reached the slip road. Ported from the iOS
// HighwayActions with no road.
fun LazyGridScope.rampCards(session: Session, close: () -> Unit) {
    if (!session.rampsOpen) return
    for (mode in RampMode.entries) {
        item(key = mode.title) {
            HighwayCard(mode.glyph, mode.title, mode.detail, (session.tool as? RampTool)?.mode == mode) {
                session.beginRamp(mode)
                close()
            }
        }
    }
}

// The Roundabout slips card of the road catalogue's Tools tab. Ported from
// the iOS RoadTools.
fun LazyGridScope.roundaboutSlipsCard(session: Session, close: () -> Unit) {
    if (!session.rampsOpen) return
    item(key = "Roundabout slips") {
        HighwayCard(
            Glyph.ROUNDABOUT_SLIPS, "Roundabout slips", "Add matching turns", session.tool is RoundaboutSlipsTool,
        ) {
            session.roundaboutSlips()
            close()
        }
    }
}

// Add exit and Add entrance on the card of an inspected highway. They
// start at the kerb nearest the tap, and the card closes as the tool opens.
@Composable
fun InspectedRampActions(inspection: Inspection, road: UInt, point: Point) {
    if (!inspection.showsRamps(road)) return
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (mode in RampMode.entries) {
            HighwayCard(mode.glyph, mode.title, mode.detail, active = false, Modifier.weight(1f)) {
                inspection.beginRamp(mode, road, point)
            }
        }
    }
}

// A card that opens a tool: a glyph, a name and what it does.
@Composable
private fun HighwayCard(
    glyph: Glyph, title: String, detail: String, active: Boolean, modifier: Modifier = Modifier, open: () -> Unit,
) {
    Column(
        modifier.catalogueCard(active).clickable(role = Role.Button, onClick = open)
            .semantics(mergeDescendants = true) {}.defaultMinSize(minHeight = 82.dp).fillMaxWidth().padding(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(glyph, size = 24.dp)
        BasicText(title, style = heading.copy(textAlign = TextAlign.Center))
        BasicText(detail, style = caption.copy(color = ink.copy(alpha = 0.75f), textAlign = TextAlign.Center))
    }
}

// The links under the Highways tab: the guided exit and entrance, the
// slip road by hand and the interchanges. Ported from the iOS catalogue.
@Composable
fun HighwayLinks(session: Session, close: () -> Unit) {
    val slip = RampTool.slipRoad
    val open = session.rampsOpen
    @Composable
    fun Link(title: String, detail: String, enabled: Boolean, modifier: Modifier, action: () -> Unit) = Column(
        modifier.defaultMinSize(minHeight = 44.dp).alpha(if (enabled) 1f else 0.45f)
            .background(ink.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
            .clickable(enabled && !session.loading, role = Role.Button, onClick = action)
            .semantics(mergeDescendants = true) {}.padding(vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(1.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BasicText(title, style = heading.copy(textAlign = TextAlign.Center), maxLines = 1, overflow = TextOverflow.Ellipsis)
        BasicText(detail, style = caption.copy(textAlign = TextAlign.Center), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }

    val links = buildList<@Composable (Modifier) -> Unit> {
        if (slip != null) {
            add { Link(RampMode.EXIT.title, "Leave highway", open, it) { session.beginRamp(RampMode.EXIT); close() } }
            add { Link(RampMode.ENTRANCE.title, "Join highway", open, it) { session.beginRamp(RampMode.ENTRANCE); close() } }
            add { Link(slip.name, "Draw manually", open, it) { session.street(slip); close() } }
        }
        add {
            Link("Interchanges", "Place a layout", true, it) {
                session.layoutMemory.group = 1
                session.roadMemory.group = ROAD_LAYOUTS_TAB
            }
        }
    }
    // Four in a row on a phone on its side, two on a phone held upright.
    val count = if (windowHeight() < 480.dp) 4 else 2
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        for (row in links.chunked(count)) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { for (link in row) link(Modifier.weight(1f)) }
        }
    }
}
