package com.playroadwright.game

// How often the traffic is drawn. A phone that saves power or runs hot
// gets 60 frames a second at most.
object TrafficRefresh {
    // Android's PowerManager.THERMAL_STATUS_SEVERE. Hotter states count up.
    const val SEVERE = 3

    data class Range(val minimum: Float, val maximum: Float, val preferred: Float)

    // `maximum` is what the screen can show, or 0 when it is not known.
    // `thermal` is a thermal status from Android's PowerManager.
    fun range(maximum: Int, lowPower: Boolean, thermal: Int): Range {
        val limited = lowPower || thermal >= SEVERE
        val peak = minOf(if (maximum > 0) maximum else 60, if (limited) 60 else 120).toFloat()
        return Range(minOf(30f, peak), peak, peak)
    }
}
