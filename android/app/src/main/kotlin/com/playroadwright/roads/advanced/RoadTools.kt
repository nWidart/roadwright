package com.playroadwright.roads.advanced

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.advanced.roadEditMode
import com.playroadwright.game.roads.highways.RampMode
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.roads.clipboard.copyAreaToolCard
import com.playroadwright.roads.highways.rampToolCard
import com.playroadwright.roads.highways.roundaboutSlipsToolCard
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.catalogueCard
import com.playroadwright.shared.windowHeight

// One card of the road catalogue's Tools tab. `active` marks the tool
// that is open, and `shows` hides a card the town cannot use yet.
class RoadToolCard(
    val title: String,
    val glyph: Glyph,
    val detail: String,
    val active: (Session) -> Boolean,
    val shows: (Session) -> Boolean = { true },
    val open: (Session) -> Unit,
)

// A card that opens a road edit tool in its mode.
private fun modeCard(mode: RoadEditMode, glyph: Glyph, detail: String) =
    RoadToolCard(mode.title, glyph, detail, active = { it.roadEditMode == mode }) { it.editRoads(mode) }

// The cards of the Tools tab, in the order iOS shows them. Another tool
// adds its card with one line, in its place.
val roadToolCards: List<RoadToolCard> = listOf(
    rampToolCard(RampMode.EXIT),
    rampToolCard(RampMode.ENTRANCE),
    copyAreaToolCard,
    modeCard(RoadEditMode.PAINT, Glyph.PAINT_LANE, "Reserve or reopen a lane"),
    modeCard(RoadEditMode.ADD_LANE, Glyph.ADD_LANE, "Widen for all traffic"),
    modeCard(RoadEditMode.REMOVE_LANE, Glyph.REMOVE_LANE, "Remove one kerb lane"),
    modeCard(RoadEditMode.ADD_BUS, Glyph.BUS_LANE, "Widen for buses"),
    modeCard(RoadEditMode.SMALL_BRUSH, Glyph.SMALL_BRUSH, "Cut a 12 m strip"),
    modeCard(RoadEditMode.LARGE_BRUSH, Glyph.LARGE_BRUSH, "Cut a 36 m strip"),
    roundaboutSlipsToolCard,
    modeCard(RoadEditMode.CLEAR_TRAFFIC, Glyph.CLEAR_TRAFFIC, "Remove vehicles only"),
)

// The Tools tab of the road catalogue, its name and glyph.
val roadToolsTab = "Tools" to Glyph.ROAD_TOOLS

// The cards of the Tools tab, two to a row, or four on a phone on its
// side, as on iOS. They take the whole width of the catalogue's grid.
fun LazyGridScope.roadToolItems(session: Session, close: () -> Unit) {
    item(span = { GridItemSpan(maxLineSpan) }) {
        val cards = roadToolCards.filter { it.shows(session) }
        val columns = if (windowHeight() < 480.dp) 4 else 2
        Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
            for (row in cards.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    for (card in row) {
                        Box(Modifier.weight(1f)) { RoadToolCardView(card, session, close) }
                    }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun RoadToolCardView(card: RoadToolCard, session: Session, close: () -> Unit) {
    Column(
        Modifier.fillMaxWidth().catalogueCard(card.active(session))
            .clickable(!session.loading, role = Role.Button) {
                card.open(session)
                close()
            }
            .defaultMinSize(minHeight = 82.dp).padding(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        GlyphImage(card.glyph, size = 24.dp)
        BasicText(card.title, style = heading.copy(fontSize = 14.sp, textAlign = TextAlign.Center))
        BasicText(
            card.detail,
            style = caption.copy(color = ink.copy(alpha = 0.75f), textAlign = TextAlign.Center, fontWeight = FontWeight.Normal))
    }
}
