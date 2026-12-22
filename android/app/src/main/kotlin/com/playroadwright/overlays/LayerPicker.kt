package com.playroadwright.overlays

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.Covers
import com.playroadwright.caption
import com.playroadwright.covering
import com.playroadwright.fontAboveNormal
import com.playroadwright.game.accounts.wholeNumber
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.transit.BusTool
import com.playroadwright.game.overlays.TrafficOverlay
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.study.MapStudy
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.map.paint
import com.playroadwright.paper
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.Glyph
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.shared.ToolLabel
import com.playroadwright.shared.windowHeight
import com.playroadwright.shared.windowWidth
import com.playroadwright.statistics.StatisticsLink
import com.playroadwright.sun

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
    val active = layers.shownLayer
    ToolLabel(
        "Layers", OverlayGlyphs.LAYERS,
        Modifier.clickable(session.map != null, role = Role.Button) { showLayerPicker(progress, sheets) }
            .clearAndSetSemantics {
                contentDescription = "Map layers"
                stateDescription = active?.title ?: "Off"
            }
            // The yellow keeps clear of the name in large text.
            .padding(horizontal = 1.dp)
            .background(if (active != null) sun else Color.Transparent, RoundedCornerShape(14.dp))
            .padding(horizontal = 3.dp))
}

fun showLayerPicker(progress: Progress, sheets: Sheets) = sheets.show("Map layers") { LayerPicker(progress, sheets) }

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
        // Large system text is capped, as in the bar, so each name fits
        // its half of the sheet.
        for (row in options.chunked(2)) BarText {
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
        StatisticsLink(progress, sheets, back = { showLayerPicker(progress, sheets) }, leave = sheets::close)
    }
}

// The key under the balance, while a layer shows and no tool draws. A bus
// line is drawn over the demand, so the key stays for it. It also has the
// layer read again when the clock stops, so a paused map shows the step it
// stopped on.
@Composable
fun MapLayerKey(layers: MapLayers, inspection: Inspection, covers: Covers, study: MapStudy) {
    val session = layers.session
    LaunchedEffect(session.playing) { if (!session.playing) layers.clockStopped() }
    val overlay = layers.overlay ?: return
    if (session.drawing && session.tool !is BusTool) return
    BarText {
        LayerKey(
            layers, inspection, overlay, study.field.hint,
            Modifier.padding(start = 6.dp, top = 6.dp, end = 6.dp).covering(covers))
    }
}

// The key of the layer over the map: its title, how many fall in each band,
// a filter for one band with Find next, All and ×, and a fold. Noise and
// air show one field of colour until the player opens a band: `field` says
// what its colours mean.
@Composable
private fun LayerKey(
    layers: MapLayers, inspection: Inspection, overlay: TrafficOverlay, field: String, modifier: Modifier,
) {
    val layer = overlay.layer
    // The fold lives with the layers, so it stays as it was while the key
    // is off the screen: while a tool draws, or the menu fills a short
    // window.
    val collapsed = layers.foldedKey == layer
    fun fold(folded: Boolean) {
        layers.foldedKey = if (folded) layer else null
    }
    val bands = layer.scale.bands
    val density = LocalDensity.current
    // Where the key starts on the screen. Find next fits a match into
    // what lies below it, above the bar. Only a tap reads it, so moving
    // the key never draws it again.
    var top by remember { mutableFloatStateOf(0f) }
    val tall = windowHeight().value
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
                        fold(!collapsed)
                    }
                    .padding(start = 10.dp, top = 4.dp, bottom = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphImage(Glyph.MORE, Modifier.rotate(if (collapsed) 180f else 0f), size = 12.dp)
                Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    val title = layer.title + (overlay.filter?.let { " · " + bands[it].label } ?: "")
                    KeyLine(title, caption.copy(fontWeight = FontWeight.Bold))
                    KeyLine(detail(overlay), small)
                }
            }
            overlay.filter?.let { filter ->
                val found = overlay.counts[filter] > 0
                BasicText(
                    "All",
                    Modifier.defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
                        .semantics { contentDescription = "Show all groups" }
                        .clickable(role = Role.Button) {
                            fold(false)
                            layers.filterLayer(null)
                        }
                        .padding(vertical = 14.dp),
                    style = caption.copy(textAlign = TextAlign.Center))
                BasicText(
                    if (found) "Find next" else "No matches",
                    Modifier.defaultMinSize(minHeight = 44.dp).padding(vertical = 6.dp)
                        .background(if (found) sun else Color.Transparent, CircleShape)
                        .clickable(found, role = Role.Button) {
                            fold(true)
                            inspection.dismiss()
                            layers.findNext(wide.toDouble(), maxOf(60.0, tall - top - 132.0))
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
        // A long key leaves room for the map on a phone on its side, and ends
        // above the bar, which takes two rows in large text.
        val bars = WindowInsets.safeDrawing.asPaddingValues()
        val free = windowHeight() - bars.calculateTopPadding() - bars.calculateBottomPadding() -
            if (fontAboveNormal()) 244.dp else 170.dp
        Column(
            Modifier.heightIn(max = minOf(maxOf(120f, tall * 0.4f).dp, maxOf(48.dp, free)))
                .verticalScroll(rememberScrollState()),
        ) {
            Legend(layers, overlay, field)
        }
    }
}

// The key under its title: what the colours mean, and a button for each band.
@Composable
private fun Legend(layers: MapLayers, overlay: TrafficOverlay, field: String) {
    val layer = overlay.layer
    val bands = layer.scale.bands
    val small = caption.copy(fontSize = 11.sp)
    val large = fontAboveNormal()

    @Composable
    fun Words(text: String, top: Dp = 0.dp) = BasicText(
        text, Modifier.fillMaxWidth().padding(start = 6.dp, top = top, end = 6.dp),
        style = small.copy(textAlign = TextAlign.Center))

    if (layer.isDemand) {
        val choices = listOf(MapLayer.DEMAND, MapLayer.LIVE)
        RoadSegments(choices.map { it.measure }, choices.indexOf(layer), "Bus demand") { layers.showLayer(choices[it]) }
        Words("● Home    ■ Work    ·    Larger marks mean more workers", top = 4.dp)
    }
    val hint = if (overlay.filter != null) "" else if (overlay.hasField) field else overlay.freight?.hint.orEmpty()
    if (hint.isNotEmpty()) Words(hint)
    // How the field gets darker, or how many are in each band.
    val total = maxOf(1, overlay.counts.sum())
    val thick = if (overlay.showsField) 7.dp else 4.dp
    Canvas(Modifier.padding(top = 3.dp).fillMaxWidth().height(thick).clip(CircleShape)) {
        if (overlay.showsField) {
            val (pale, deep) = if (layer == MapLayer.AIR) AIR_FIELD else NOISE_FIELD
            drawRect(Brush.horizontalGradient(0f to paper, 0.1f to Color(paint(pale)), 1f to Color(paint(deep))))
            return@Canvas
        }
        var x = 0f
        for ((i, count) in overlay.counts.withIndex()) {
            val width = size.width * count / total
            drawRect(Color(paint(bands[i].rgb)), Offset(x, 0f), Size(width, size.height))
            x += width
        }
    }
    if (overlay.showsField) Words("Filter plots by penalty", top = 5.dp)
    val columns = if (large) minOf(3, bands.size) else if (bands.size > 6) 4 else bands.size
    Column(Modifier.padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(1.dp)) {
        for (row in bands.indices.chunked(columns)) {
            Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                for (i in row) {
                    val active = overlay.filter == i
                    Column(
                        Modifier.weight(1f).fillMaxHeight().defaultMinSize(minHeight = 48.dp)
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
                            Modifier.fillMaxWidth().height(7.dp).background(Color(paint(bands[i].rgb)), CircleShape)
                                .border(0.6.dp, ink, CircleShape))
                        BasicText(
                            bands[i].label, style = small.copy(textAlign = TextAlign.Center), maxLines = if (large) 2 else 1)
                        BasicText(
                            wholeNumber(overlay.counts[i].toLong()), style = small.copy(fontWeight = FontWeight.Bold),
                            maxLines = 1)
                    }
                }
                // The bands of a short last row line up with those above.
                repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

// The colours of the thinnest and the thickest smoke and noise on the map.
private val AIR_FIELD = 0xff9014 to 0xff1e14
private val NOISE_FIELD = 0x9049ef to 0x4a0dcd

// What the key says under its title: the commute that Find next shows,
// or what the layer measures and how many it counts.
private fun detail(overlay: TrafficOverlay): String {
    val survey = overlay.survey
    val selected = overlay.selected
    if (survey != null && selected != null) {
        val count = survey.corridors[selected].count
        return "Corridor ${selected + 1}/${survey.corridors.size} · $count worker" + if (count == 1) "" else "s"
    }
    overlay.freight?.let { return "${it.title} · ${it.total}" }
    val count = overlay.counts.sum()
    return "${overlay.layer.measure} · ${wholeNumber(count.toLong())} ${overlay.layer.unit}" + if (count == 1) "" else "s"
}

// A line of the layer key. It keeps to one line, shrinking to 70%, as on
// iOS. When even that is too wide, as on a narrow phone, it wraps rather
// than end in dots.
@Composable
private fun KeyLine(text: String, style: TextStyle) = BoxWithConstraints {
    val least = style.copy(fontSize = style.fontSize * 0.7f)
    val measurer = rememberTextMeasurer()
    val wide = remember(text, least) { measurer.measure(text, least, softWrap = false).size.width }
    val oneLine = wide <= constraints.maxWidth
    BasicText(
        text, style = style, maxLines = if (oneLine) 1 else Int.MAX_VALUE, overflow = TextOverflow.Ellipsis,
        autoSize = TextAutoSize.StepBased(least.fontSize, style.fontSize))
}
