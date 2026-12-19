package com.playroadwright.game

import java.text.NumberFormat
import kotlin.math.abs
import uniffi.roadwright_native.Status

// An amount of money, as every screen writes it. A gain only gets its plus
// sign where a loss could stand beside it.
fun dollars(value: Int, signed: Boolean = true): String {
    val sign = if (value < 0) "−" else if (signed && value > 0) "+" else ""
    return sign + "$" + NumberFormat.getIntegerInstance().format(abs(value.toLong()))
}

// What the bar at the top shows for the town's money.
val Status.budgetLabel: String get() = if (freeBuild) "Free build" else dollars(budget, signed = false)
