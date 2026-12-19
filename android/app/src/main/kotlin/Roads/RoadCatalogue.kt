package com.playroadwright

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.game.Session
import com.playroadwright.game.StreetTool
import com.playroadwright.game.budgetLabel
import com.playroadwright.game.street
import uniffi.roadwright_native.RoadChoice

// The Roads button of the play bar opens the road catalogue. Picking a
// road opens the street tool.
val roads = ToolEntry(
    title = "Roads",
    glyph = Glyph.ROAD,
    open = ::showRoads,
    partner = { (it as? StreetTool)?.let(::StreetPartner) },
)

fun showRoads(session: Session, sheets: Sheets) = sheets.show { RoadCatalogue(session, sheets::close) }

// The roads the town can build. Only the plain street so far. The other
// kinds and their tabs come with the roads track.
@Composable
fun RoadCatalogue(session: Session, close: () -> Unit) {
    var category by remember { mutableIntStateOf(0) }
    val level = session.status?.level ?: 1u
    val open = session.tool as? StreetTool
    Catalogue(
        title = "Roads",
        tabs = listOf("Streets" to Glyph.TWO_WAY),
        category = category,
        choose = { category = it },
        close = close,
        info = {
            BasicText(
                "Level $level · ${session.status?.budgetLabel.orEmpty()}",
                style = caption.copy(color = ink.copy(alpha = 0.72f), fontWeight = FontWeight.Bold), maxLines = 1)
        },
        footer = {
            Divider()
            Row(Modifier.padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                HistoryButtons(session)
            }
        },
    ) {
        items(StreetTool.roads.take(1), key = { it.index.toInt() }) { road ->
            val locked = road.level > level
            RoadCard(
                road, locked, selected = open?.road == road,
                Modifier.clickable(!locked && !session.loading, role = Role.Button) {
                    session.street(road)
                    close()
                })
        }
    }
}

@Composable
private fun RoadCard(road: RoadChoice, locked: Boolean, selected: Boolean, modifier: Modifier) {
    val lanes = when {
        road.backward.toInt() > 0 -> "${road.forward}+${road.backward} lanes"
        road.forward.toInt() == 1 -> "1 lane"
        else -> "${road.forward} lanes"
    }
    Column(modifier.catalogueCard(selected)) {
        Box(Modifier.fillMaxWidth().height(84.dp)) {
            RoadIllustration(road, Modifier.matchParentSize().alpha(if (locked) 0.45f else 1f))
            if (locked) {
                BasicText(
                    "Level ${road.level}",
                    Modifier.align(Alignment.TopEnd).padding(4.dp).background(paper, CircleShape).padding(5.dp),
                    style = caption.copy(fontWeight = FontWeight.Bold))
            } else if (selected) {
                Box(
                    Modifier.align(Alignment.TopEnd).padding(5.dp).background(ink, CircleShape).padding(3.dp),
                ) { GlyphImage(Glyph.CHECK, size = 14.dp, colour = sun) }
            }
        }
        CardText(road.name, "${road.speed} km/h\n$lanes")
    }
}

// One arrow per lane, between rows of trees.
@Composable
private fun RoadIllustration(road: RoadChoice, modifier: Modifier) {
    val surface = Color(MapArtwork.surface(road.speed.toFloat() / 3.6f))
    val marks = if (road.speed >= 120u) Color.White else ink
    Canvas(modifier.background(Color(0xFFBAE08A))) {
        val forward = road.forward.toInt()
        val backward = road.backward.toInt()
        val count = forward + backward
        val lane = minOf(16.dp.toPx(), (size.width - 22.dp.toPx()) / maxOf(2, count))
        val left = (size.width - count * lane) / 2
        val crown = 5.dp.toPx()
        for (x in listOf(5.dp.toPx(), size.width - 5.dp.toPx())) {
            var y = if (x < 10.dp.toPx()) 12.dp.toPx() else 26.dp.toPx()
            while (y < size.height) {
                drawCircle(Color(0x9900C000), crown, Offset(x + 1.dp.toPx(), y + 2.dp.toPx()))
                drawCircle(Color(0xFF5CAD47), crown, Offset(x, y))
                y += 32.dp.toPx()
            }
        }
        val dash = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 4.dp.toPx()))
        for (i in 0 until count) {
            val x = left + i * lane
            drawRect(surface, Offset(x, 0f), Size(lane, size.height))
            for (side in listOf(i, i + 1)) {
                val outer = side == 0 || side == count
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
