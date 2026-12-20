package com.playroadwright

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.game.Inspection
import com.playroadwright.game.MapLayer
import com.playroadwright.game.MapLayers
import com.playroadwright.game.Progress
import com.playroadwright.game.TrafficOverlay
import com.playroadwright.game.wholeNumber

// The glyphs of the layer button and the statistics.
internal object OverlayGlyphs {
    // Three sheets stacked on each other.
    val LAYERS = Glyph(
        floatArrayOf(12f, 3.5f, 21f, 8f, 12f, 12.5f, 3f, 8f, 12f, 3.5f),
        floatArrayOf(3f, 12f, 12f, 16.5f, 21f, 12f),
        floatArrayOf(3f, 16f, 12f, 20.5f, 21f, 16f))
    // A line rising over two axes.
    val CHART = Glyph(
        floatArrayOf(4f, 4f, 4f, 20f, 20f, 20f),
        floatArrayOf(7f, 16f, 11f, 11f, 14f, 14f, 20f, 7f))
}

// The Map layers button of the play bar, after the clock as on iOS. It
// sits on yellow while a layer shows.
@Composable
fun LayerButton(progress: Progress, sheets: Sheets) {
    val layers = progress.layers
    val session = layers.session
    val active = layers.overlay?.layer
    ToolLabel(
        "Layers", OverlayGlyphs.LAYERS,
        Modifier.clickable(session.map != null, role = Role.Button) { showLayerPicker(progress, sheets) }
            .semantics(mergeDescendants = true) {
                contentDescription = "Map layers"
                stateDescription = active?.title ?: "Off"
            }
            .padding(horizontal = 4.dp),
        selected = active != null)
}

fun showLayerPicker(progress: Progress, sheets: Sheets) = sheets.show { LayerPicker(progress, sheets) }

// Every layer in two columns, then Off and the way to the statistics.
// Picking a layer leaves the sheet open, so the next can be tried. Off
// closes it.
@Composable
private fun LayerPicker(progress: Progress, sheets: Sheets) {
    val layers = progress.layers
    val active = layers.overlay?.layer
    val options = MapLayer.entries.filter { it != MapLayer.LIVE } + listOf(null)
    Column(
        Modifier.widthIn(max = 420.dp).verticalScroll(rememberScrollState()).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        for (row in options.chunked(2)) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                for (layer in row) {
                    val selected = layer == active || (layer == MapLayer.DEMAND && active == MapLayer.LIVE)
                    BasicText(
                        layer?.title ?: "Off",
                        Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                            .background(if (selected) sun else Color.Transparent, RoundedCornerShape(12.dp))
                            .semantics { this.selected = selected }
                            .clickable(role = Role.Button) {
                                layers.showLayer(layer)
                                if (layer == null) sheets.close()
                            }
                            .padding(vertical = 12.dp),
                        style = heading.copy(fontSize = 14.sp, textAlign = TextAlign.Center), maxLines = 1)
                }
            }
        }
        Box(Modifier.padding(vertical = 6.dp).fillMaxWidth().height(1.dp).background(ink.copy(alpha = 0.16f)))
        StatisticsLink(progress, sheets) { showLayerPicker(progress, sheets) }
    }
}

// The key under the balance, while a layer shows and no tool draws. It
// also has the layer read again when the clock stops, so a paused map
// shows the step it stopped on.
@Composable
fun MapLayerKey(layers: MapLayers, inspection: Inspection, covers: Covers) {
    val session = layers.session
    LaunchedEffect(session.playing) { if (!session.playing) layers.clockStopped() }
    val overlay = layers.overlay ?: return
    if (session.drawing) return
    BarText { LayerKey(layers, inspection, overlay, Modifier.padding(start = 6.dp, top = 6.dp, end = 6.dp).covering(covers)) }
}

// The key of the layer over the map: its title, how many fall in each band,
// a filter for one band with Find next, All and ×, and a fold.
@Composable
fun LayerKey(layers: MapLayers, inspection: Inspection, overlay: TrafficOverlay, modifier: Modifier = Modifier) {
    var collapsed by rememberSaveable(overlay.layer) { mutableStateOf(false) }
    val layer = overlay.layer
    val bands = layer.scale.bands
    val density = LocalDensity.current
    // Where the key starts on the screen. Find next fits a match into
    // what lies below it, above the bar.
    var top by remember { mutableFloatStateOf(0f) }
    val room = windowHeight().value - top
    val wide = windowWidth().value
    val small = caption.copy(fontSize = 11.sp)
    Column(
        modifier.widthIn(max = 382.dp).fillMaxWidth()
            .onGloballyPositioned { top = with(density) { it.positionInWindow().y.toDp().value } }
            .shadow(4.dp, RoundedCornerShape(18.dp), ambientColor = ink, spotColor = ink)
            .background(paper, RoundedCornerShape(18.dp)).padding(horizontal = 4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                    .clickable(onClickLabel = if (collapsed) "Show legend" else "Hide legend", role = Role.Button) {
                        collapsed = !collapsed
                    }
                    .padding(start = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(Glyph.MORE, Modifier.rotate(if (collapsed) 180f else 0f), size = 12.dp)
                Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    val title = layer.title + (overlay.filter?.let { " · " + bands[it].label } ?: "")
                    BasicText(title, style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    BasicText(detail(overlay), style = small, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            overlay.filter?.let { filter ->
                val found = overlay.counts[filter] > 0
                BasicText(
                    "All",
                    Modifier.defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                        .semantics { contentDescription = "Show all groups" }
                        .clickable(role = Role.Button) {
                            collapsed = false
                            layers.filterLayer(null)
                        }
                        .padding(vertical = 14.dp),
                    style = caption.copy(textAlign = TextAlign.Center))
                BasicText(
                    if (found) "Find next" else "No matches",
                    Modifier.defaultMinSize(minHeight = 44.dp).padding(vertical = 6.dp)
                        .background(if (found) sun else Color.Transparent, CircleShape)
                        .clickable(found, role = Role.Button) {
                            collapsed = true
                            inspection.dismiss()
                            layers.findNext(wide.toDouble(), maxOf(60.0, room - 132.0))
                        }
                        .padding(horizontal = 8.dp, vertical = 8.dp),
                    style = caption.copy(fontWeight = FontWeight.Bold), maxLines = 1)
            }
            Box(
                Modifier.size(44.dp).semantics { contentDescription = "Turn off map layer" }
                    .clickable(role = Role.Button) { layers.showLayer(null) },
                contentAlignment = Alignment.Center,
            ) {
                GlyphImage(Glyph.CLOSE, size = 16.dp)
            }
        }
        if (collapsed) return@Column
        if (layer.isDemand) {
            val choices = listOf(MapLayer.DEMAND, MapLayer.LIVE)
            LayerSegments(choices.map { it.measure }, choices.indexOf(layer), "Bus demand") {
                layers.showLayer(choices[it])
            }
            BasicText(
                "● Home    ■ Work    ·    Larger marks mean more workers",
                Modifier.fillMaxWidth().padding(top = 4.dp), style = small.copy(textAlign = TextAlign.Center),
                maxLines = 1)
        }
        val total = maxOf(1, overlay.counts.sum())
        Canvas(Modifier.padding(top = 3.dp).fillMaxWidth().height(4.dp).clip(CircleShape)) {
            var x = 0f
            for ((i, count) in overlay.counts.withIndex()) {
                val width = size.width * count / total
                drawRect(Color(paint(bands[i].rgb)), androidx.compose.ui.geometry.Offset(x, 0f),
                    androidx.compose.ui.geometry.Size(width, size.height))
                x += width
            }
        }
        Row(Modifier.padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(1.dp)) {
            for ((i, band) in bands.withIndex()) {
                val active = overlay.filter == i
                Column(
                    Modifier.weight(1f).defaultMinSize(minHeight = 44.dp)
                        .background(if (active) sun else Color.Transparent, RoundedCornerShape(9.dp))
                        .semantics { selected = active }
                        .clickable(onClickLabel = if (active) "Show all" else "Show only this group", role = Role.Button) {
                            layers.filterLayer(i)
                        }
                        .padding(horizontal = 2.dp, vertical = 3.dp),
                    verticalArrangement = Arrangement.spacedBy(1.dp, Alignment.CenterVertically),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(
                        Modifier.fillMaxWidth().height(7.dp).background(Color(paint(band.rgb)), CircleShape)
                            .border(0.6.dp, ink, CircleShape))
                    BasicText(band.label, style = small, maxLines = 1)
                    BasicText(
                        wholeNumber(overlay.counts[i].toLong()), style = small.copy(fontWeight = FontWeight.Bold),
                        maxLines = 1)
                }
            }
        }
    }
}

// What the key says under its title: the commute that Find next shows,
// or what the layer measures and how many it counts.
private fun detail(overlay: TrafficOverlay): String {
    val survey = overlay.survey
    val selected = overlay.selected
    if (survey != null && selected != null) {
        val count = survey.corridors[selected].count
        return "Corridor ${selected + 1}/${survey.corridors.size} · $count worker" + if (count == 1) "" else "s"
    }
    val count = overlay.counts.sum()
    val measure = if (overlay.freight?.grouped == true) "Districts · worst supply" else overlay.layer.measure
    return "$measure · ${wholeNumber(count.toLong())} ${overlay.layer.unit}" + if (count == 1) "" else "s"
}

// A row of choices, one of them chosen, as the iOS segmented picker.
@Composable
internal fun LayerSegments(options: List<String>, chosen: Int, name: String, pick: (Int) -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(ink.copy(alpha = 0.07f), RoundedCornerShape(9.dp)).padding(2.dp)
            .semantics { contentDescription = name },
    ) {
        for ((i, option) in options.withIndex()) {
            val on = i == chosen
            BasicText(
                option,
                Modifier.weight(1f).defaultMinSize(minHeight = 32.dp)
                    .background(if (on) Color.White else Color.Transparent, RoundedCornerShape(7.dp))
                    .semantics { selected = on }
                    .clickable(role = Role.Tab) { pick(i) }
                    .padding(vertical = 8.dp),
                style = caption.copy(fontWeight = if (on) FontWeight.Bold else FontWeight.Normal, textAlign = TextAlign.Center),
                maxLines = 1)
        }
    }
}
