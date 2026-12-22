package com.playroadwright.game.transit

import java.text.Collator

// A figure of the line list, as the web's line manager names it.
enum class BusColumn(val title: String) {
    NAME("Name"),
    FLEET("Fleet"),
    ON_BOARD("On board"),
    WAITING("Waiting");

    // The first tap on a figure puts the most first.
    val startsUp: Boolean get() = this == NAME

    fun of(line: BusLine): Int = when (this) {
        NAME -> 0
        FLEET -> if (line.paused) 0 else line.buses.size
        ON_BOARD -> line.aboard
        WAITING -> line.waiting.sum()
    }
}

// How the line list is sorted. Without a column it keeps the order in which
// the lines were made.
data class BusOrder(val column: BusColumn? = null, val up: Boolean = true) {
    // A tap on a column sorts by it. Another tap turns the order round.
    fun by(next: BusColumn) = BusOrder(next, if (next == column) !up else next.startsUp)

    fun sorted(lines: List<BusLine>): List<BusLine> {
        val column = column ?: return lines.sortedBy { it.id }
        val order = if (column == BusColumn.NAME) Comparator<BusLine> { a, b -> compareNames(a.name, b.name) }
        else compareBy { column.of(it) }
        return lines.sortedWith((if (up) order else order.reversed()).thenBy { it.id })
    }
}

private val runs = Regex("\\d+|\\D+")

// Line 9 comes before Line 10.
private fun compareNames(a: String, b: String): Int {
    val collator = Collator.getInstance().apply { strength = Collator.SECONDARY }
    val left = runs.findAll(a).map { it.value }.toList()
    val right = runs.findAll(b).map { it.value }.toList()
    for ((one, other) in left.zip(right)) {
        val both = if (one[0].isDigit() && other[0].isDigit()) one.toBigInteger().compareTo(other.toBigInteger())
        else collator.compare(one, other)
        if (both != 0) return both
    }
    return left.size - right.size
}

// The buses of the periods of a draft, set by their number or by the gap
// between them, as the web's schedule does it.
data class BusSteps(
    // The most buses the route and the minimum gap have use for. Null before
    // there is a route.
    val limit: Int?,
    val byGap: Boolean,
    // The fewest buses. A period may have none, a service all day may not.
    val fewest: Int,
) {
    // The buses after a press on plus or minus. Null when that does nothing.
    fun step(buses: Int, plus: Boolean): Int? {
        // A longer gap means fewer buses.
        val more = plus != byGap
        if (more) return (buses + 1).takeIf { buses < MOST && (limit == null || buses < limit) }
        // Buses past the limit do not change the gap, so skip them.
        val next = if (byGap && limit != null && buses > limit) limit - 1 else buses - 1
        return maxOf(next, fewest).takeIf { it < buses }
    }

    companion object {
        // A line has at most this many buses.
        const val MOST = 6
    }
}
