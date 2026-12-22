package com.playroadwright.layouts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.withSave
import com.playroadwright.buildings.LocalLots
import com.playroadwright.caption
import com.playroadwright.game.Session
import com.playroadwright.game.junctions.junctions
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.ROAD_LAYOUTS_TAB
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.group
import com.playroadwright.game.layouts.interchange
import com.playroadwright.game.layouts.layoutMemory
import com.playroadwright.game.layouts.reachedLayout
import com.playroadwright.game.roads.roadMemory
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.paper
import com.playroadwright.roads.LOCK
import com.playroadwright.roads.RoadPill
import com.playroadwright.roads.RoadSegments
import com.playroadwright.roads.highways.LAYOUT_ROUNDABOUTS
import com.playroadwright.roads.highways.LAYOUT_TURN_LANES
import com.playroadwright.roads.showRoads
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.ToolLabel
import com.playroadwright.shared.catalogueCard
import com.playroadwright.shared.drawGlyph
import com.playroadwright.sun
import uniffi.roadwright_native.LayoutChoice

// The Layouts tab of the road catalogue.
val layoutsTab = "Layouts" to Glyph.LAYOUT_ROUNDABOUTS

private val layoutGroups = listOf("Roundabouts", "Interchanges", "Turn lanes")

private fun layoutGroupHint(group: Int) = when (group) {
    0 -> "For a junction, a road or open ground"
    1 -> "Preview any layout · Drag to rotate"
    else -> "Add left-turn lanes to a road or junction"
}

// Above the layout cards: the group, what its layouts do and Edit
// junctions, which opens the junction tool.
@Composable
fun LayoutOptions(session: Session, close: () -> Unit) {
    val memory = session.layoutMemory
    RoadSegments(layoutGroups, memory.group, "Junction layouts") { memory.group = it }
    Row(verticalAlignment = Alignment.CenterVertically) {
        BasicText(
            layoutGroupHint(memory.group), Modifier.weight(1f).padding(end = 8.dp),
            style = heading.copy(fontWeight = FontWeight.Normal))
        RoadPill("Edit junctions", ink.copy(alpha = 0.06f), ink) {
            session.junctions()
            close()
        }
    }
}

// The layout cards of the group the catalogue shows. A card the town has
// not reached shows its level, and only an interchange may still be
// previewed. Ported from the iOS LayoutCards.
fun LazyGridScope.layoutCards(session: Session, close: () -> Unit) {
    val group = session.layoutMemory.group
    items(LayoutTool.choices.filter { it.group == group }, key = { it.index.toInt() }) { choice ->
        LayoutChoiceCard(session, choice) {
            session.chooseLayout(choice, previewOnly = !session.reachedLayout(choice))
            close()
        }
    }
}

// One layout card. `pick` runs on a tap, which a locked card takes only
// for an interchange. The junction panel shares it.
@Composable
internal fun LayoutChoiceCard(session: Session, choice: LayoutChoice, pick: () -> Unit) {
    val locked = !session.reachedLayout(choice)
    val selected = (session.tool as? LayoutTool)?.choice?.index == choice.index
    LayoutCard(
        choice, locked, selected,
        Modifier.clickable(
            !(locked && !choice.interchange) && !session.loading, role = Role.Button,
            onClickLabel = if (locked) "Preview on the map without building" else null, onClick = pick,
        ))
}

@Composable
private fun LayoutCard(choice: LayoutChoice, locked: Boolean, selected: Boolean, modifier: Modifier) {
    Column(modifier.catalogueCard(selected)) {
        Box(Modifier.fillMaxWidth().height(96.dp)) {
            LayoutIllustration(choice, Modifier.matchParentSize().then(if (locked) Modifier.layoutGreyed() else Modifier))
            if (locked) {
                Row(
                    Modifier.align(Alignment.TopEnd).padding(4.dp).background(paper, CircleShape).padding(5.dp),
                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphImage(Glyph.LOCK, size = 11.dp)
                    BasicText("Level ${choice.level}", style = caption.copy(fontWeight = FontWeight.Bold))
                }
            } else if (selected) {
                Box(Modifier.align(Alignment.TopEnd).padding(5.dp).background(ink, CircleShape).padding(3.dp)) {
                    GlyphImage(Glyph.CHECK, size = 14.dp, colour = sun)
                }
            }
        }
        Box(Modifier.fillMaxWidth().defaultMinSize(minHeight = 54.dp).padding(4.dp), contentAlignment = Alignment.Center) {
            BasicText(choice.name, style = heading.copy(fontSize = 14.sp, textAlign = TextAlign.Center))
        }
    }
}

// One drawing for every interchange card. Cards draw on the main thread.
private val cardMap by lazy { LayoutMap() }

// A roundabout from above, a junction with a left-turn arrow, or an
// interchange drawn from its own roads.
@Composable
private fun LayoutIllustration(choice: LayoutChoice, modifier: Modifier) {
    val roads = remember(choice) { if (choice.interchange) LayoutMap.Roads(choice.illustration) else null }
    Canvas(modifier.background(Color(LocalLots.current.grass))) {
        val turn = choice.turn
        when {
            turn != null -> turnLanes(crossroads = turn == 0u)
            roads != null -> {
                val zoom = size.minDimension / 490
                drawIntoCanvas {
                    it.nativeCanvas.withSave {
                        translate(size.width / 2, size.height / 2)
                        scale(zoom, zoom)
                        cardMap.ramps(this, roads, zoom / density)
                    }
                }
            }
            else -> roundabout(choice.index.toInt())
        }
    }
}

private fun DrawScope.roundabout(index: Int) {
    val radius = (if (index == 0) 14 else if (index == 1) 23 else 29).dp.toPx()
    val twoLanes = index == 2
    val middle = center
    for (outline in listOf(true, false)) {
        val colour = if (outline) ink else paper
        for (sign in listOf(-1f, 1f)) {
            val arms = (if (outline) 14 else 10).dp.toPx()
            drawLine(colour, middle + Offset(0f, sign * radius), Offset(middle.x, middle.y + sign * size.height / 2), arms)
            drawLine(colour, middle + Offset(sign * radius, 0f), Offset(middle.x + sign * size.width / 2, middle.y), arms)
        }
        val ring = ((if (twoLanes) 12 else 7) + if (outline) 4 else 0).dp.toPx()
        drawCircle(colour, radius, middle, style = Stroke(ring))
    }
    for (sign in listOf(-1f, 1f)) {
        val faint = ink.copy(alpha = 0.5f)
        val hair = 1.dp.toPx()
        drawLine(faint, middle + Offset(0f, sign * radius), Offset(middle.x, middle.y + sign * size.height / 2), hair)
        drawLine(faint, middle + Offset(sign * radius, 0f), Offset(middle.x + sign * size.width / 2, middle.y), hair)
    }
    if (twoLanes) {
        val dash = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()))
        drawCircle(ink, radius, middle, style = Stroke(1.dp.toPx(), pathEffect = dash))
    }
}

// A road across, with a side road down, or a crossroads, and the arrow of
// a left turn.
private fun DrawScope.turnLanes(crossroads: Boolean) {
    val y = center.y + if (crossroads) 0f else -14.dp.toPx()
    for ((colour, width) in listOf(ink to 29.dp.toPx(), paper to 25.dp.toPx())) {
        drawLine(colour, Offset(0f, y), Offset(size.width, y), width)
        drawLine(colour, Offset(center.x, if (crossroads) 0f else y), Offset(center.x, size.height), width)
    }
    val box = 22.dp.toPx()
    drawGlyph(Glyph.LAYOUT_TURN_LANES, ink, Offset(center.x - box * 0.75f, y - box / 3), box)
}

// Little colour, as iOS draws a layout the town has not reached.
private val layoutGrey = Paint().apply {
    colorFilter = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.2f) })
}

private fun Modifier.layoutGreyed() = drawWithContent {
    drawIntoCanvas { canvas ->
        canvas.saveLayer(Size(size.width, size.height).toRect(), layoutGrey)
        drawContent()
        canvas.restore()
    }
}

// In the junction tool's bar: the road catalogue on its Layouts tab, as
// the iOS bar offers it.
@Composable
fun NewLayoutsButton(session: Session, sheets: Sheets) {
    ToolLabel(
        "New layouts", Glyph.LAYOUT_ROUNDABOUTS,
        Modifier.clickable(role = Role.Button) {
            session.roadMemory.group = ROAD_LAYOUTS_TAB
            showRoads(session, sheets)
        }.padding(horizontal = 8.dp))
}
