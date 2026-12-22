package com.playroadwright.progression

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.mapLayer
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.largeFont
import com.playroadwright.overlays.OverlayGlyphs
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.windowWidth
import com.playroadwright.sun
import uniffi.roadwright_native.GoalTone
import uniffi.roadwright_native.GrowthNotes
import uniffi.roadwright_native.LastDay
import uniffi.roadwright_native.TownVital
import uniffi.roadwright_native.TrendPoint

// The town now, in four numbers. Each row is a button for the map layer
// that shows where its number comes from, as on the web.
@Composable
internal fun TownNumbers(vitals: List<TownVital>, shown: MapLayer?, show: (TownVital) -> Unit) {
    Column(Modifier.reportCard(padding = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        for (vital in vitals) VitalRow(vital, on = shown != null && shown == vital.layer.mapLayer) { show(vital) }
        BasicText(
            "Tap a number to show it on the map.", Modifier.padding(start = 10.dp, end = 10.dp, bottom = 6.dp),
            style = reportFootnote.copy(color = ink.copy(alpha = 0.78f)))
    }
}

@Composable
private fun VitalRow(vital: TownVital, on: Boolean, show: () -> Unit) {
    val spoken = listOf(vital.title, vital.value, vital.note).filter { it.isNotEmpty() }.joinToString(", ")
    val shape = RoundedCornerShape(12.dp)
    val row = Modifier.fillMaxWidth()
        .then(if (on) Modifier.background(sun.copy(alpha = 0.28f), shape).border(2.dp, ink, shape) else Modifier)
        .defaultMinSize(minHeight = 48.dp)
        .clickable(onClickLabel = if (on) "Hide on the map" else "Show on the map", role = Role.Button, onClick = show)
        // A selected button would read as a checkbox, so say it in words.
        .clearAndSetSemantics {
            contentDescription = spoken
            if (on) stateDescription = "On the map"
        }
        .padding(horizontal = 10.dp, vertical = 6.dp)
    if (largeFont()) {
        Column(row, verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically)) {
            VitalWords(vital, on)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                BasicText(vital.value, Modifier.weight(1f), style = reportHeadline)
                LayerMark(on)
            }
        }
        return
    }
    Row(row, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        VitalWords(vital, on, Modifier.weight(1f))
        // Large text and a narrow screen need all the room there is.
        val scale = LocalDensity.current.fontScale
        if (vital.trend.isNotEmpty() && windowWidth() >= 340.dp * scale) TrendLine(vital.trend)
        // Room for "156 cars", so that the lines stand in one column.
        Box(Modifier.defaultMinSize(minWidth = 68.dp * scale), contentAlignment = Alignment.CenterEnd) {
            BasicText(vital.value, style = reportHeadline)
        }
        LayerMark(on)
    }
}

@Composable
private fun VitalWords(vital: TownVital, on: Boolean, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        BasicText(vital.title, style = heading)
        if (vital.note.isNotEmpty()) BasicText(vital.note, style = reportFootnote)
        if (on) BasicText("On the map. Tap to hide.", style = reportFootnote.copy(fontWeight = FontWeight.Bold))
    }
}

@Composable
private fun LayerMark(on: Boolean) = GlyphImage(OverlayGlyphs.LAYERS, Modifier.alpha(if (on) 1f else 0.6f), size = 20.dp)

// Rust gives points from 0 to 1, with a gap wherever there was no reading.
@Composable
private fun TrendLine(lines: List<List<TrendPoint>>) {
    Spacer(Modifier.size(60.dp, 22.dp).drawWithCache {
        val path = Path()
        for (line in lines) {
            line.forEachIndexed { i, point ->
                val x = point.x * size.width
                val y = point.y * size.height
                if (i == 0) path.moveTo(x, y)
                // A reading on its own shows as a dot.
                if (i > 0 || line.size == 1) path.lineTo(x, y)
            }
        }
        val stroke = Stroke(2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
        onDrawBehind { drawPath(path, ink, style = stroke) }
    })
}

// Only for towns without city levels. The goals say more in the others.
@Composable
internal fun GrowthCard(growth: GrowthNotes) {
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReportHeader(growth.title)
        BasicText(growth.pace, style = reportBody)
        if (growth.sum.isNotEmpty()) BasicText(growth.sum, style = reportFootnote)
    }
}

// How the last day went. Late workers are the money that traffic costs.
@Composable
internal fun LastDayCard(day: LastDay) {
    val warning = GoalTone.WARNING.colour
    Column(Modifier.reportCard(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (day.title.isNotEmpty()) {
            ReportRow(
                day.title, day.day, Modifier.semantics(mergeDescendants = true) { heading() }, reportHeadline, reportBody)
            ReportRow(
                "Operating result", day.result, Modifier.semantics(mergeDescendants = true) {},
                valueStyle = if (day.loss) reportHeadline.copy(color = warning) else reportHeadline)
        }
        if (day.onTime.isNotEmpty()) {
            ReportRow(
                "Workers on time", day.onTime, Modifier.semantics(mergeDescendants = true) {}, valueStyle = reportHeadline)
            Box(Modifier.fillMaxWidth().height(4.dp).background(ink.copy(alpha = 0.15f), CircleShape)) {
                Box(Modifier.fillMaxWidth(day.share).height(4.dp).background(ink, CircleShape))
            }
        }
        if (day.note.isNotEmpty()) BasicText(day.note, style = reportFootnote)
        if (day.warning.isNotEmpty()) {
            BasicText(day.warning, style = reportFootnote.copy(color = warning, fontWeight = FontWeight.Bold))
        }
    }
}
