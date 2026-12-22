package com.playroadwright.buildings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.toRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.ToolButton
import com.playroadwright.ToolEntry
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.BuildingTool.Mode
import com.playroadwright.game.buildings.available
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.buildings.copyWithUnlimitedBuildings
import com.playroadwright.game.buildings.shortName
import com.playroadwright.game.buildings.summary
import com.playroadwright.game.buildings.whenDeckRead
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.shared.CardText
import com.playroadwright.shared.Catalogue
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.catalogueCard
import com.playroadwright.sun
import uniffi.roadwright_native.BuildingChoice

// The Buildings button of the play bar opens the building catalogue.
// Picking a building, Move or Remove opens the building tool.
val buildings = ToolEntry(
    partner = { (it as? BuildingTool)?.let(::BuildingPartner) },
    button = ToolButton("Buildings", Glyph.HOUSE, ::showBuildings),
)

// The catalogue opens once the deck is read, so it opens at its full
// size and does not grow under the finger.
fun showBuildings(session: Session, sheets: Sheets) = session.whenDeckRead {
    sheets.show("Buildings") { BuildingCatalogue(session, sheets::close) }
}

private val tabs = listOf(
    "Homes" to Glyph.HOUSE, "Shops" to Glyph.SHOP, "Offices" to Glyph.OFFICE, "Production" to Glyph.FACTORY,
)

// The red of Remove, in the catalogue and on the button that confirms.
internal val REMOVE = Color(0xFFB82924)

// The tab the player saw last. It outlives the tool and a turn of the
// phone, as the iOS catalogue keeps it in the root view. The pictures
// set it back to Homes before each test.
internal var catalogueTab by mutableIntStateOf(0)

// A building with no cards left keeps only a hint of its colours: roof,
// grass and street.
private val GREY = Paint().apply { colorFilter = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.12f) }) }

// Every building model in four tabs. In a deck, each card shows how many
// are left, and one with none left cannot be picked. It follows the deck
// of the town as the town changes. Ported from the iOS BuildingCatalogue.
@Composable
fun BuildingCatalogue(session: Session, close: () -> Unit) {
    val open = session.tool as? BuildingTool
    val choices = session.deck.choices
    // Null when the town has no deck.
    val cards = if (session.deck.limited) choices.sumOf { (it.remaining ?: 0u).toInt() } else null
    val lots = LocalLots.current

    fun pick(mode: Mode) {
        session.buildings(mode)
        close()
    }

    Catalogue(
        title = "Buildings",
        tabs = tabs,
        category = catalogueTab,
        choose = { catalogueTab = it },
        close = close,
        info = {
            if (choices.isNotEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (cards == null) GlyphImage(Glyph.INFINITY, size = 16.dp)
                    BasicText(
                        when (cards) {
                            null -> "Unlimited"
                            0 -> "Empty deck"
                            else -> "$cards left"
                        },
                        style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1)
                }
            }
        },
        footer = {
            if (cards != null) {
                Row(
                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                        .background(if (cards == 0) sun else ink.copy(alpha = 0.06f), CircleShape)
                        .clickable(!session.loading, role = Role.Button) {
                            catalogueTab = 0
                            close()
                            session.copyWithUnlimitedBuildings()
                        },
                    horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(Glyph.COPY, size = 16.dp)
                    BasicText("Copy with unlimited buildings", style = heading.copy(fontSize = 14.sp))
                }
            }
            Divider()
            BarText {
                Row(Modifier.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    HistoryButtons(session)
                    Spacer(Modifier.weight(1f))
                    Action("Move", Glyph.MOVE, ink) { pick(Mode.Move) }
                    Spacer(Modifier.weight(1f))
                    Action("Remove", Glyph.TRASH, REMOVE) { pick(Mode.Remove) }
                }
            }
        },
    ) {
        items(choices.filter { it.kind.toInt() == catalogueTab }, key = { it.model.toInt() }) { choice ->
            BuildingCard(
                choice, lots, selected = open?.mode == Mode.Place(choice.model),
                Modifier.clickable(choice.available && !session.loading, role = Role.Button) { pick(Mode.Place(choice.model)) }
                    // TalkBack reads the name with all its facts, then the
                    // count once, as VoiceOver reads the iOS card.
                    .clearAndSetSemantics {
                        contentDescription = "${choice.shortName}, ${choice.facts}"
                        stateDescription = choice.remaining?.let { "$it left" } ?: "Unlimited"
                    })
        }
    }
}

@Composable
private fun Action(title: String, glyph: Glyph, colour: Color, action: () -> Unit) = Row(
    Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button, onClick = action).padding(horizontal = 6.dp),
    horizontalArrangement = Arrangement.spacedBy(5.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    GlyphImage(glyph, size = 16.dp, colour = colour)
    BasicText(title, style = heading.copy(color = colour, fontSize = 14.sp))
}

@Composable
private fun BuildingCard(choice: BuildingChoice, lots: LotArt, selected: Boolean, modifier: Modifier) {
    Column(modifier.catalogueCard(selected)) {
        Miniature(choice, lots, selected)
        CardText(choice.shortName, choice.summary)
    }
}

// The building from above on its lot, with its entrance on a street.
@Composable
private fun Miniature(choice: BuildingChoice, lots: LotArt, selected: Boolean) {
    // Painted once, then kept with the map's own full-size roofs.
    val roof = remember(choice.model) { lots.roof(choice.model.toInt(), FULL_ART)?.asImageBitmap() }
    val grey = if (choice.available) Modifier else Modifier.drawWithContent {
        drawIntoCanvas { it.saveLayer(size.toRect(), GREY) }
        drawContent()
        drawIntoCanvas { it.restore() }
    }
    Box(Modifier.fillMaxWidth().height(if (choice.kind == 3u) 78.dp else 94.dp).then(grey).background(Color(lots.grass))) {
        Column {
            if (roof != null) {
                Image(
                    roof, null,
                    Modifier.weight(1f).fillMaxWidth().padding(start = 8.dp, top = 12.dp, end = 8.dp),
                    alignment = Alignment.BottomCenter, contentScale = ContentScale.Fit)
            } else {
                Spacer(Modifier.weight(1f))
            }
            Canvas(Modifier.fillMaxWidth().height(8.dp).background(paper)) {
                drawLine(
                    ink.copy(alpha = 0.3f), Offset(0f, size.height / 2), Offset(size.width, size.height / 2),
                    1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 4.dp.toPx())))
            }
        }
        val remaining = choice.remaining
        if (remaining != null) {
            BasicText(
                if (remaining == 0u) "None left" else "×$remaining",
                Modifier.align(Alignment.TopEnd).padding(5.dp).background(paper, CircleShape)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
                style = caption.copy(fontWeight = FontWeight.Bold))
        } else if (selected) {
            Box(Modifier.align(Alignment.TopEnd).padding(5.dp).background(ink, CircleShape).padding(3.dp)) {
                GlyphImage(Glyph.CHECK, size = 14.dp, colour = sun)
            }
        }
    }
}
