package com.playroadwright.inspection

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.game.inspection.BuildingReport
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.inspection.InspectionDetail
import com.playroadwright.game.inspection.busReach
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.ink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import kotlin.math.roundToInt
import uniffi.roadwright_native.BuildingNotes
import uniffi.roadwright_native.BusReach

// What a building card shows under its title: how satisfied its people
// are, then its needs or its people, one tab at a time.
@Composable
fun BuildingDetails(inspection: Inspection, detail: InspectionDetail, building: BuildingReport, layers: MapLayers) {
    val notes = detail.frame.building ?: return
    val rows = inspection.people(detail)
    BusReachCard(inspection, building, layers)
    ScoreCard(notes)
    val people = inspection.inspector.people
    // Each tab takes taps over 44 dp but draws 32 dp high, on a track 2 dp
    // wider all round.
    Row(
        Modifier.fillMaxWidth().drawBehind {
            val inset = 4.dp.toPx()
            drawRoundRect(
                ink.copy(alpha = 0.08f), Offset(0f, inset), Size(size.width, size.height - 2 * inset),
                CornerRadius(10.dp.toPx()))
        }.padding(horizontal = 2.dp),
    ) {
        val held = if (building.residents) "Residents" else "Workers"
        for ((title, choice) in listOf("Needs" to false, "$held ${rows.size}" to true)) {
            Box(
                Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                    .semantics { selected = people == choice }
                    .clickable(role = Role.Tab) { inspection.inspector = inspection.inspector.copy(people = choice) }
                    .padding(vertical = 6.dp)
                    .background(if (people == choice) Color.White else Color.Transparent, RoundedCornerShape(8.dp)),
                contentAlignment = Alignment.Center,
            ) {
                BasicText(title, style = cardBold)
            }
        }
    }
    if (people) People(inspection, building, notes, rows) else Needs(inspection, building, notes)
}

@Composable
private fun Needs(inspection: Inspection, building: BuildingReport, notes: BuildingNotes) {
    val supplied = building.supplied
    if (supplied != null) {
        CardWords(notes.products, cardBold)
        for (product in building.takes) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphImage(if (product in supplied) Glyph.SUPPLIED else Glyph.WAITING, size = 16.dp)
                BasicText(product, style = cardText)
            }
        }
    } else if (building.takes.isNotEmpty()) {
        CardWords("Takes " + building.takes.joinToString(" or ").lowercase())
    }
    building.makes?.let { CardWords("Makes " + it.lowercase()) }
    if (notes.capacity.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            notes.capacity.forEachIndexed { i, line -> CardWords(line, if (i == 0) cardBold else cardText) }
        }
    }
    building.stock?.let { CardWords(it) }
    if (notes.emissions.isNotEmpty()) CardWords(notes.emissions)
    for (need in building.needs) {
        Divider()
        Row(verticalAlignment = Alignment.CenterVertically) {
            BasicText(need.title, Modifier.weight(1f), style = cardBold)
            BasicText(
                when (need.state) {
                    "pending" -> "Pending"
                    "met" -> "Met"
                    else -> "−${(need.cost * 100).roundToInt()} pts"
                },
                style = cardText)
        }
        CardWords(need.why)
        need.fix?.let { CardWords(it, cardText.copy(fontWeight = FontWeight.Medium)) }
        need.point?.let { point ->
            Row(
                Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                    inspection.focus(point)
                    inspection.inspector = inspection.inspector.opened(false)
                },
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(Glyph.SCOPE, size = 16.dp)
                BasicText("Show on map", style = cardBold)
            }
        }
    }
}

// How the people here can commute by bus and how they commute now, while
// the map shows bus demand. It reads again with each reading of the layer.
@Composable
private fun BusReachCard(inspection: Inspection, building: BuildingReport, layers: MapLayers) {
    val reading = layers.overlay?.takeIf { it.layer.isDemand }
    var reach by remember { mutableStateOf<BusReach?>(null) }
    LaunchedEffect(reading, building.id) { reach = if (reading == null) null else inspection.busReach(building) }
    val shown = reach ?: return
    Column(
        Modifier.fillMaxWidth().background(REACH, RoundedCornerShape(12.dp)).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        CardWords("Estimated bus reach", cardBold)
        CardWords(shown.access)
        CardWords("Commuting now", cardBold)
        CardWords(shown.commuting)
    }
}

private val REACH = Color(0xFFE2F2EB)
