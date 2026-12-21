package com.playroadwright.inspection

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.inspection.BuildingReport
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.ink
import com.playroadwright.shared.Divider
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import java.util.Locale
import kotlin.math.roundToInt

// What a building card shows: its people, how satisfied they are, then
// its needs or its people, one tab at a time.
@Composable
fun BuildingDetails(inspection: Inspection, building: BuildingReport, lots: LotArt) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        lots.roof(building.model, 6f)?.let {
            Image(it.asImageBitmap(), null, Modifier.size(40.dp))
        }
        Column {
            BasicText(building.occupancy, style = cardBold)
            BasicText(
                if (building.shoppers > 0) "${building.shopping} of ${building.shoppers} here now"
                else "${building.shopping} here now",
                style = cardText)
        }
    }
    val score = "${(building.satisfaction * 100).roundToInt()}%"
    CardWords("Satisfaction · $score${if (building.provisional) " · Provisional" else ""}", cardBold)
    if (building.needs.any { it.state == "pending" }) {
        CardWords("No measured drive to work yet.")
    } else if (!building.hasTrip) {
        CardWords("No completed trip yet.")
    }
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
        for ((title, choice) in listOf("Needs" to false, (if (building.residents) "Residents" else "Workers") to true)) {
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
    if (people) ResidentsAndWorkers(inspection, building) else Needs(inspection, building)
}

@Composable
private fun Needs(inspection: Inspection, building: BuildingReport) {
    val locale = LocalConfiguration.current.locales[0]
    val supplied = building.supplied
    if (supplied != null) {
        CardWords("${supplied.size} of ${building.takes.size} products supplied", cardBold)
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
    building.stock?.let { CardWords(it) }
    for (need in building.needs) {
        Divider()
        Row(verticalAlignment = Alignment.CenterVertically) {
            BasicText(need.title, Modifier.weight(1f), style = cardBold)
            BasicText(
                when (need.state) {
                    "pending" -> "Pending"
                    "met" -> "Met"
                    else -> "−${String.format(locale, "%.1f", need.cost * 100)} pts"
                },
                style = cardText)
        }
        CardWords(need.why)
        need.fix?.let { CardWords(it, cardText.copy(fontWeight = FontWeight.Medium)) }
        need.point?.let { point ->
            Row(
                Modifier.defaultMinSize(minHeight = 44.dp).clickable(role = Role.Button) {
                    inspection.focus(point)
                    inspection.inspector = inspection.inspector.copy(expanded = false)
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

@Composable
private fun ResidentsAndWorkers(inspection: Inspection, building: BuildingReport) {
    val locale = LocalConfiguration.current.locales[0]
    val list = building.people
    when {
        list.isEmpty() -> CardWords(if (building.residents) "Nobody lives here yet." else "Nobody works here yet.")
        building.residents -> CardWords("${list.count { it.works }} employed · ${list.count { it.driving }} driving")
        else -> CardWords("${list.count { it.here }} at work now")
    }
    val drives = list.mapNotNull { it.drive }
    if (drives.isNotEmpty()) CardWords("Mean commute · ${ratio(drives.average().toFloat(), locale)}")
    for (person in list) {
        Divider()
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp)
                .clickable(role = Role.Button) { inspection.inspectPerson(person.id) },
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                BasicText(person.name, style = cardBold)
                BasicText(person.doing, style = cardText)
                val feeling = person.feeling.split("-").joinToString(" ") { word ->
                    word.replaceFirstChar { it.titlecase(locale) }
                }
                BasicText(feeling + (person.drive?.let { " · " + ratio(it, locale) } ?: ""), style = cardText)
            }
            if (person.letter) {
                GlyphImage(Glyph.ENVELOPE, Modifier.semantics { contentDescription = "Open letter" }, size = 16.dp)
            }
            GlyphImage(Glyph.FORWARD, size = 14.dp)
        }
    }
}

private fun ratio(value: Float, locale: Locale) = String.format(locale, "%.1f", value) + "× empty roads"
