package com.playroadwright.game.statistics

import com.playroadwright.game.Session
import com.playroadwright.game.map.Point
import kotlin.math.roundToInt
import uniffi.roadwright_native.TownReading

// The lines of one chart, from 0 to 1 across and down. A missing reading
// breaks the line. Ported from the iOS HistoryPlot.
class HistoryPlot(values: List<Double?>) {
    private val known = values.filterNotNull()
    val low: Double? = known.minOrNull()
    val high: Double? = known.maxOrNull()
    val lines: List<List<Point>>

    init {
        val found = mutableListOf<MutableList<Point>>()
        if (low != null && high != null) {
            for ((i, reading) in values.withIndex()) {
                if (reading == null) continue
                if (i == 0 || values[i - 1] == null) found += mutableListOf<Point>()
                val x = if (values.size == 1) 1.0 else i.toDouble() / (values.size - 1)
                val y = if (high == low) 0.5 else (high - reading) / (high - low)
                found.last() += Point(x, y)
            }
        }
        lines = found
    }
}

// The readings of the last `hours` game hours, and the one the charts
// read: the chosen one, or the latest.
class ReadingWindow(history: List<TownReading>, hours: Int, selection: Int?) {
    val samples: List<TownReading> = history.takeLast(hours * 2 + 1)
    val index: Int = selection?.coerceAtMost(samples.size - 1) ?: (samples.size - 1)

    val last: Int get() = samples.size - 1

    // How far across the chart the reading sits.
    val fraction: Double get() = if (last > 0) index.toDouble() / last else 1.0

    // The reading nearest a point that far across.
    fun nearest(fraction: Double): Int = (fraction.coerceIn(0.0, 1.0) * last).roundToInt()
}

// The town's readings this session, one every 30 game minutes, after what
// is queued before.
suspend fun Session.townReadings(): List<TownReading> {
    var readings = emptyList<TownReading>()
    enqueue { readings = ask { it.statistics() }.orEmpty() }.join()
    return readings
}
