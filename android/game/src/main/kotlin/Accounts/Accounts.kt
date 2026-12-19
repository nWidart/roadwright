package com.playroadwright.game

import java.text.NumberFormat
import java.util.Locale
import kotlin.math.abs
import uniffi.roadwright_native.Status

// An amount of money, as every screen writes it. A gain only gets its plus
// sign where a loss could stand beside it.
fun dollars(value: Int, signed: Boolean = true): String {
    val sign = if (value < 0) "−" else if (signed && value > 0) "+" else ""
    return sign + "$" + grouping().format(abs(value.toLong()))
}

// Making a formatter is slow, and the bar asks for one with every step.
// Keep one for each thread, and make a new one when the language changes.
private val formats = ThreadLocal<Pair<Locale, NumberFormat>>()

private fun grouping(): NumberFormat {
    val locale = Locale.getDefault()
    formats.get()?.let { (made, format) -> if (made == locale) return format }
    return NumberFormat.getIntegerInstance(locale).also { formats.set(locale to it) }
}

// What the bar at the top shows for the town's money.
val Status.budgetLabel: String get() = if (freeBuild) "Free build" else dollars(budget, signed = false)
