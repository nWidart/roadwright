package com.playroadwright.roads

import androidx.compose.foundation.Canvas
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.toRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.ToolButton
import com.playroadwright.ToolEntry
import com.playroadwright.buildings.LocalLots
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.accounts.budgetLabel
import com.playroadwright.game.layouts.ROAD_LAYOUTS_TAB
import com.playroadwright.game.roads.RoadRemovalTool
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.ROAD_TOOLS_TAB
import com.playroadwright.game.roads.advanced.roadEditGroup
import com.playroadwright.game.roads.removeRoads
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.layouts.LayoutOptions
import com.playroadwright.layouts.layoutCards
import com.playroadwright.layouts.layoutsTab
import com.playroadwright.map.paint
import com.playroadwright.paper
import com.playroadwright.roads.advanced.RoadModePicker
import com.playroadwright.roads.advanced.rememberRoadModeChoice
import com.playroadwright.roads.advanced.roadToolItems
import com.playroadwright.roads.advanced.roadToolsTab
import com.playroadwright.roads.highways.HighwayLinks
import com.playroadwright.shared.CardText
import com.playroadwright.shared.Catalogue
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.HistoryButtons
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.catalogueCard
import com.playroadwright.shared.drawGlyph
import com.playroadwright.sun
import uniffi.roadwright_native.RoadChoice

// The Roads button of the play bar opens the road catalogue. Picking a
// road opens the street tool. Bulldoze opens the road removal tool.
val roads = ToolEntry(
    partner = {
        when (it) {
            is StreetTool -> StreetPartner(it)
            is RoadRemovalTool -> RemovalPartner(it)
            else -> null
        }
    },
    button = ToolButton("Roads", Glyph.ROAD, ::showRoads),
)

fun showRoads(session: Session, sheets: Sheets) = sheets.show("Roads") { RoadCatalogue(session, sheets::close) }

internal val roadTabs = listOf("Streets" to Glyph.TWO_WAY, "One-way" to Glyph.ONE_WAY, "Highways" to Glyph.HIGHWAY)

// The roads the town can build, by group: streets, one-way roads and
// highways. A divided highway builds one side or both ways at once. The
// mode above the cards draws, upgrades, reshapes, lays a grid or builds a
// parallel road, and the Tools tab holds the lane and traffic tools.
@Composable
fun RoadCatalogue(session: Session, close: () -> Unit) {
    val level = session.status?.level ?: 1u
    // The tab and the choice for divided highways outlast the sheet, as
    // they do on iOS. Pick the tab once as the sheet opens, not again when
    // the phone turns.
    val memory = session.roadMemory
    rememberSaveable {
        memory.group = session.roadEditGroup()
        true
    }
    val category = memory.group
    val bothWays = memory.bothWays
    val mode = rememberRoadModeChoice(session)
    val layouts = category == ROAD_LAYOUTS_TAB
    Catalogue(
        title = "Roads",
        tabs = roadTabs + roadToolsTab + layoutsTab,
        category = category,
        choose = { memory.group = it },
        close = close,
        info = {
            BasicText(
                "Level $level · ${session.status?.budgetLabel.orEmpty()}",
                style = caption.copy(color = ink.copy(alpha = 0.72f), fontWeight = FontWeight.Bold), maxLines = 1)
        },
        options = {
            if (layouts) {
                LayoutOptions(session, close)
            } else if (category != ROAD_TOOLS_TAB) RoadModePicker(session, mode, close) {
                if (category == 2) {
                    RoadSegments(
                        listOf("Both ways", "One side"), if (bothWays) 0 else 1, "Divided highways",
                    ) { memory.bothWays = it == 0 }
                    HighwayLinks(session, close)
                }
            }
        },
        footer = {
            Divider()
            Row(Modifier.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                HistoryButtons(session)
                Spacer(Modifier.weight(1f))
                Row(
                    Modifier.defaultMinSize(minHeight = 44.dp)
                        .clickable(!session.loading, role = Role.Button) {
                            session.removeRoads()
                            close()
                        }
                        .clearAndSetSemantics { contentDescription = "Bulldoze roads" }
                        .padding(horizontal = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(Glyph.TRASH, size = 18.dp, colour = removalRed)
                    BasicText("Bulldoze", style = heading.copy(color = removalRed))
                }
                Spacer(Modifier.weight(1f))
            }
        },
    ) {
        if (category == ROAD_TOOLS_TAB) {
            roadToolItems(session, close)
        } else if (layouts) {
            layoutCards(session, close)
        } else {
            items(StreetTool.roads.filter { it.group.toInt() == category }, key = { it.index.toInt() }) { road ->
                val paired = mode.paired(road, bothWays)
                val locked = road.level > level
                RoadCard(
                    road, paired, locked, selected = mode.selected(session, road, paired),
                    Modifier.clickable(!locked && !session.loading, role = Role.Button) {
                        mode.pick(session, road, paired)
                        close()
                    })
            }
        }
    }
}

// The red of a button that takes something away.
val removalRed = Color(0xFFB82924)

@Composable
internal fun RoadCard(road: RoadChoice, paired: Boolean, locked: Boolean, selected: Boolean, modifier: Modifier) {
    val lanes = when {
        paired -> "${road.forward}+${road.forward} lanes"
        road.backward.toInt() > 0 -> "${road.forward}+${road.backward} lanes"
        road.forward.toInt() == 1 -> "1 lane"
        else -> "${road.forward} lanes"
    }
    Column(modifier.catalogueCard(selected)) {
        Box(Modifier.fillMaxWidth().height(84.dp)) {
            RoadIllustration(road, paired, Modifier.matchParentSize().then(if (locked) Modifier.greyed() else Modifier))
            if (locked) {
                Row(
                    Modifier.align(Alignment.TopEnd).padding(4.dp).background(paper, CircleShape).padding(5.dp),
                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(Glyph.LOCK, size = 11.dp)
                    BasicText("Level ${road.level}", style = caption.copy(fontWeight = FontWeight.Bold))
                }
            } else if (selected) {
                Box(
                    Modifier.align(Alignment.TopEnd).padding(5.dp).background(ink, CircleShape).padding(3.dp),
                ) { GlyphImage(Glyph.CHECK, size = 14.dp, colour = sun) }
            }
        }
        CardText(road.name, "${road.speed} km/h\n$lanes")
    }
}

// One arrow per lane, between rows of trees. A divided highway built both
// ways has a green median between its carriageways.
@Composable
private fun RoadIllustration(road: RoadChoice, paired: Boolean, modifier: Modifier) {
    val art = LocalLots.current.map
    val paved = art.roads.surface(road.speed.toFloat() / 3.6f)
    val surface = Color(paint(paved.colour))
    val marks = Color(paint(paved.ink))
    val grass = Color(LocalLots.current.grass)
    val crowns = art.trees.first().coats.mapNotNull { it.fill }
    Canvas(modifier.background(grass)) {
        val forward = road.forward.toInt()
        val backward = if (paired) forward else road.backward.toInt()
        val count = forward + backward
        val gap = if (paired) 8.dp.toPx() else 0f
        val lane = minOf(16.dp.toPx(), (size.width - 22.dp.toPx() - gap) / maxOf(2, count))
        val left = (size.width - count * lane - gap) / 2
        val crown = 5.dp.toPx()
        for (x in listOf(5.dp.toPx(), size.width - 5.dp.toPx())) {
            var y = if (x < 10.dp.toPx()) 12.dp.toPx() else 26.dp.toPx()
            while (y < size.height) {
                // The leaves of a tree, and the light on them.
                drawCircle(Color(paint(crowns[2])), crown, Offset(x, y))
                drawCircle(Color(paint(crowns[3])), crown * 0.6f, Offset(x - crown / 5, y - crown / 5))
                y += 32.dp.toPx()
            }
        }
        val dash = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 4.dp.toPx()))
        for (i in 0 until count) {
            val x = left + i * lane + if (paired && i >= backward) gap else 0f
            drawRect(surface, Offset(x, 0f), Size(lane, size.height))
            for (side in listOf(i, i + 1)) {
                val outer = side == 0 || side == count || (paired && side == backward)
                if (!outer && side == i) continue
                val edge = if (side == i) x else x + lane
                drawLine(
                    if (outer) ink else marks.copy(alpha = 0.6f), Offset(edge, 0f), Offset(edge, size.height),
                    (if (outer) 2 else 1).dp.toPx(), pathEffect = if (outer || side == backward) null else dash)
            }
            // Lanes on the left run down, the others up.
            val arrow = if (i < backward) Glyph.DOWN else Glyph.UP
            val box = 16.dp.toPx()
            drawGlyph(arrow, marks, Offset(x + lane / 2 - box / 2, size.height / 2 - box / 2), box)
        }
    }
}

// The name of the open road tool in its bar. It opens the road catalogue.
@Composable
fun RoadMenuButton(title: String, session: Session, sheets: Sheets) {
    Row(
        Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) { showRoads(session, sheets) }
            .padding(horizontal = 8.dp).semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(title, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 2)
        GlyphImage(Glyph.MORE, size = 12.dp)
    }
}

// A button with a word on a coloured pill, as Done, Cancel and Remove.
@Composable
fun RoadPill(title: String, colour: Color, text: Color, description: String? = null, onClick: () -> Unit) {
    BasicText(
        title,
        Modifier.defaultMinSize(minHeight = 44.dp).background(colour, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .then(if (description == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = description })
            .padding(horizontal = 14.dp, vertical = 12.dp),
        style = heading.copy(fontSize = 14.sp, color = text))
}

// Almost no colour, as iOS draws a road the town has not reached.
private val grey = Paint().apply { colorFilter = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.1f) }) }

private fun Modifier.greyed() = drawWithContent {
    drawIntoCanvas { canvas ->
        canvas.saveLayer(size.toRect(), grey)
        drawContent()
        canvas.restore()
    }
}
