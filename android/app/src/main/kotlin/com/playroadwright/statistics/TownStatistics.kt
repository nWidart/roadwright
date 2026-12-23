package com.playroadwright.statistics

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.playroadwright.BarText
import com.playroadwright.Spinner
import com.playroadwright.caption
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.overlays.MapLayer
import com.playroadwright.game.progression.Progress
import com.playroadwright.game.statistics.HistoryPlot
import com.playroadwright.game.statistics.ReadingWindow
import com.playroadwright.game.statistics.townReadings
import com.playroadwright.game.transit.Transit
import com.playroadwright.game.transit.buses
import com.playroadwright.heading
import com.playroadwright.ink
import com.playroadwright.map.paint
import com.playroadwright.overlays.OverlayGlyphs
import com.playroadwright.progression.ProgressGlyphs
import com.playroadwright.progression.ReportButton
import com.playroadwright.progression.ReportHeader
import com.playroadwright.roads.RoadSegments
import com.playroadwright.shared.GlyphImage
import com.playroadwright.shared.Sheets
import com.playroadwright.sun
import java.text.NumberFormat
import kotlin.math.abs
import kotlin.math.roundToInt
import uniffi.roadwright_native.TownReading

// The row that opens the town statistics, in the layers sheet and the
// town overview. `back` shows the sheet it came from again. Picking a
// layer or the buses there shows them on the map and runs `leave`, which
// closes the sheets, and the menu behind the overview.
@Composable
fun StatisticsLink(progress: Progress, sheets: Sheets, back: () -> Unit, leave: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp)
            .clickable(role = Role.Button) { sheets.show("Town statistics", tall = true) { TownStatistics(progress, back, leave) } },
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphImage(OverlayGlyphs.CHART, size = 18.dp)
        BasicText("Statistics", Modifier.weight(1f), style = heading)
        GlyphImage(ProgressGlyphs.FORWARD, Modifier.padding(end = 2.dp), size = 12.dp)
    }
}

// Six charts of the town over the last 6, 12 or 24 game hours, which all
// read the same moment. Ported from the iOS TownStatistics.
@Composable
private fun TownStatistics(progress: Progress, back: () -> Unit, leave: () -> Unit) {
    BackHandler(onBack = back)
    var history by remember { mutableStateOf(emptyList<TownReading>()) }
    var hours by rememberSaveable { mutableIntStateOf(24) }
    var selection by rememberSaveable { mutableStateOf<Int?>(null) }
    // Keep the selected reading still while the day rolls forward. A
    // selection kept through a turn of the phone still needs the readings.
    LaunchedEffect(selection == null) {
        if (selection != null && history.isNotEmpty()) return@LaunchedEffect
        progress.refreshReport { history = progress.session.townReadings() }
    }
    Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // Large system text is capped above the charts, as in the bar, so
        // the charts keep room below and no word breaks.
        BarText {
            Row(verticalAlignment = Alignment.CenterVertically) {
                BasicText(
                    "Town statistics", Modifier.weight(1f).semantics { heading() }, style = heading.copy(fontSize = 22.sp))
                ReportButton("Done", action = back)
            }
        }
        if (history.isEmpty()) {
            Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                Spinner("Reading the town")
            }
            return@Column
        }
        val range = remember(history, hours, selection) { ReadingWindow(history, hours, selection) }
        val clock = range.samples[range.index].clock
        BarText { Row(verticalAlignment = Alignment.CenterVertically) {
            BasicText(clock, Modifier.weight(1f), style = heading)
            val spans = listOf(6, 12, 24)
            Box(Modifier.widthIn(max = 210.dp)) {
                RoadSegments(spans.map { "$it h" }, spans.indexOf(hours), "Time range") {
                    hours = spans[it]
                    selection = null
                }
            }
        } }
        if (range.last > 0) BarText {
            Column {
                ReadingSlider(range, clock) { selection = it }
                Row {
                    BasicText(range.samples[0].clock, Modifier.weight(1f), style = caption)
                    BasicText(range.samples[range.last].clock, style = caption)
                }
            }
        }
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            BasicText(
                if (range.last == 0) {
                    "First reading this session. Play for 30 game minutes to add a point."
                } else {
                    "Every 30 game minutes this session. Tap a chart or move the slider to compare."
                },
                style = caption)
            val numbers = remember(LocalConfiguration.current) { NumberFormat.getNumberInstance() }
            Grid(240, Metric.entries) { ReadingChart(it, range, numbers) { index -> selection = index } }
            BasicText("Trips include deliveries. Queues count vehicles below 1 m/s with a turn ahead.", style = caption)
            ReportHeader("View on map")
            Grid(122, listOf(MapLayer.FLOW, MapLayer.USAGE, MapLayer.MOOD, MapLayer.DEMAND)) { layer ->
                Leave(layer.title) {
                    progress.layers.showLayer(layer)
                    leave()
                }
            }
            Leave("Bus performance") {
                leave()
                progress.session.buses(Transit.Request.Performance)
            }
        }
    }
}

// A button that goes from the statistics to the map.
@Composable
private fun Leave(title: String, action: () -> Unit) = BasicText(
    title,
    Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).background(sun, CircleShape)
        .clickable(role = Role.Button, onClick = action).padding(vertical = 14.dp),
    style = heading.copy(textAlign = TextAlign.Center), maxLines = 1)

// Items in as many columns of at least `minimum` dp as fit, as the iOS
// adaptive grid.
@Composable
private fun <T> Grid(minimum: Int, items: List<T>, item: @Composable (T) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = maxOf(1, ((maxWidth.value + 10) / (minimum + 10)).toInt())
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            for (row in items.chunked(columns)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    for (entry in row) Box(Modifier.weight(1f)) { item(entry) }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

// The time control: one stop for each reading in the range.
@Composable
private fun ReadingSlider(range: ReadingWindow, clock: String, choose: (Int) -> Unit) {
    val last = range.last
    BoxWithConstraints(
        Modifier.fillMaxWidth().height(44.dp)
            .semantics {
                contentDescription = "Reading time"
                stateDescription = clock
                progressBarRangeInfo = ProgressBarRangeInfo(range.index.toFloat(), 0f..last.toFloat(), maxOf(0, last - 1))
                setProgress { value ->
                    choose(value.roundToInt().coerceIn(0, last))
                    true
                }
            }
            .scrubbing(range, 12.dp, choose),
        contentAlignment = Alignment.CenterStart,
    ) {
        val travel = maxWidth - 24.dp
        Box(Modifier.padding(horizontal = 12.dp).fillMaxWidth().height(4.dp).background(ink.copy(alpha = 0.16f), CircleShape))
        Box(
            Modifier.padding(start = 12.dp).fillMaxWidth(range.fraction.toFloat()).height(4.dp)
                .background(ink, CircleShape))
        Box(
            Modifier.offset(x = travel * range.fraction.toFloat()).size(24.dp)
                .shadow(2.dp, CircleShape, ambientColor = ink, spotColor = ink).background(Color.White, CircleShape))
    }
}

// Tap or drag across to pick the nearest reading. `inset` is the room at
// each end before the first and after the last reading.
private fun Modifier.scrubbing(range: ReadingWindow, inset: Dp, choose: (Int) -> Unit): Modifier {
    fun PointerInputScope.pick(x: Float) {
        val edge = inset.toPx()
        choose(range.nearest(((x - edge) / maxOf(1f, size.width - 2 * edge)).toDouble()))
    }
    return pointerInput(range.last) { detectTapGestures { pick(it.x) } }
        .pointerInput(range.last) { detectHorizontalDragGestures { change, _ -> pick(change.position.x) } }
}

// What each chart shows, with the web chart colours so each series is
// easy to spot.
private enum class Metric(val title: String, val rgb: Int) {
    TRIPS("Average trip time", 0x245fb4),
    QUEUES("In queues", 0xa53d2a),
    MONEY("Town budget", 0x187054),
    HAPPINESS("Happiness", 0x77449d),
    PEOPLE("Population", 0x875413),
    VEHICLES("Vehicles on the road", 0x14657c);

    val colour: Color get() = Color(paint(rgb))

    fun value(sample: TownReading): Double? = when (this) {
        TRIPS -> sample.trips
        QUEUES -> sample.queues.toDouble()
        MONEY -> sample.money.toDouble()
        HAPPINESS -> sample.happiness
        PEOPLE -> sample.people.toDouble()
        VEHICLES -> sample.vehicles.toDouble()
    }

    fun format(value: Double?, numbers: NumberFormat): String {
        if (value == null) return if (this == TRIPS) "No completed trips" else "No residents"
        val number = numbers.format(value)
        return when (this) {
            TRIPS -> "$number s"
            QUEUES -> number + if (value == 1.0) " vehicle" else " vehicles"
            MONEY -> dollars(value, signed = false)
            HAPPINESS -> "$number%"
            else -> number
        }
    }
}

@Composable
private fun ReadingChart(metric: Metric, range: ReadingWindow, numbers: NumberFormat, choose: (Int) -> Unit) {
    val values = remember(range.samples) { range.samples.map(metric::value) }
    val graph = remember(values) { HistoryPlot(values) }
    val low = graph.low
    val high = graph.high
    Column(
        Modifier.fillMaxWidth().background(metric.colour.copy(alpha = 0.06f), RoundedCornerShape(16.dp))
            .semantics(mergeDescendants = true) {}.padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        BasicText(metric.title, style = heading.copy(fontSize = 14.sp))
        BasicText(
            metric.format(values[range.index], numbers),
            style = heading.copy(fontSize = 20.sp, color = metric.colour, fontWeight = FontWeight.Bold))
        if (low != null && high != null) {
            Plot(metric, graph, range, choose)
            val words = when {
                range.last == 0 -> "First reading"
                low == high && null !in values -> "Steady"
                else -> "Low ${metric.format(low, numbers)} · High ${metric.format(high, numbers)}"
            }
            BasicText(words, style = caption)
        } else {
            BasicText("No readings in this period", Modifier.defaultMinSize(minHeight = 60.dp), style = caption)
        }
    }
}

@Composable
private fun Plot(metric: Metric, graph: HistoryPlot, range: ReadingWindow, choose: (Int) -> Unit) {
    val colour = metric.colour
    Canvas(
        Modifier.fillMaxWidth().height(60.dp)
            .scrubbing(range, 5.dp, choose),
    ) {
        val inset = 5.dp.toPx()
        val left = inset
        val top = inset
        val width = size.width - 2 * inset
        val height = size.height - 2 * inset
        for (y in listOf(top, top + height / 2, top + height)) {
            drawRect(ink.copy(alpha = 0.18f), Offset(left, y), Size(width, 1.dp.toPx()))
        }
        val x = left + range.fraction.toFloat() * width
        drawLine(
            ink.copy(alpha = 0.7f), Offset(x, 0f), Offset(x, size.height), 1.dp.toPx(),
            pathEffect = PathEffect.dashPathEffect(floatArrayOf(3.dp.toPx(), 2.dp.toPx())))
        for (line in graph.lines) {
            val path = Path()
            for ((i, point) in line.withIndex()) {
                val p = Offset(left + point.x.toFloat() * width, top + point.y.toFloat() * height)
                if (i == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
                val active = abs(p.x - x) < 0.1f
                if (active || line.size == 1) drawCircle(colour, (if (active) 5 else 2).dp.toPx(), p)
            }
            drawPath(path, colour, style = Stroke(2.dp.toPx(), join = StrokeJoin.Round))
        }
    }
}
