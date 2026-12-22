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
        val order = if (column == BusColumn.NAME) byName(lines)
        else compareBy { column.of(it) }
        return lines.sortedWith((if (up) order else order.reversed()).thenBy { it.id })
    }
}

private val runs = Regex("\\d+|\\D+")

// Line 9 comes before Line 10.
private fun byName(lines: List<BusLine>): Comparator<BusLine> {
    val collator = Collator.getInstance().apply { strength = Collator.SECONDARY }
    val parts = lines.associate { line -> line.id to runs.findAll(line.name).map { it.value }.toList() }
    return Comparator { a, b ->
        val left = parts.getValue(a.id)
        val right = parts.getValue(b.id)
        left.zip(right).map { (one, other) ->
            if (one[0].isDigit() && other[0].isDigit()) one.toBigInteger().compareTo(other.toBigInteger())
            else collator.compare(one, other)
        }.firstOrNull { it != 0 } ?: (left.size - right.size)
    }
}
