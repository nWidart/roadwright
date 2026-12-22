package com.playroadwright.game.overlays

import uniffi.roadwright_native.FieldMode
import uniffi.roadwright_native.ReadingLayer

// The colours and ranges of a map layer's key. The web map uses the same
// ones, and the round trip checks that they agree.
class TrafficScale(val bands: List<Band>) {
    // A group of values from `lower` up to the next band's lower bound.
    // `rgb` is 0xRRGGBB.
    class Band(val lower: Float, val rgb: Int, val label: String)

    // The band a value falls in, or -1 below the first one.
    fun group(value: Float): Int = bands.indexOfLast { value >= it.lower }

    companion object {
        // The smallest value above none, as Swift's Double.ulpOfOne.
        private val LEAST = Math.ulp(1.0).toFloat()

        private val colours = listOf(0x8fe07a, 0xdcea5c, 0xffd43b, 0xff9530, 0xee4a3c, 0xa3215a)

        private fun ranges(vararg lower: Float): TrafficScale {
            val labels = lower.map(::number)
            return TrafficScale(lower.indices.map { i ->
                val label = when (i) {
                    0 -> "<" + labels[1]
                    lower.size - 1 -> "≥" + labels[i]
                    else -> labels[i] + "–" + labels[i + 1]
                }
                Band(lower[i], colours[i], label)
            })
        }

        // A bound as Swift prints it: 3 rather than 3.0.
        private fun number(value: Float): String =
            if (value == value.toInt().toFloat()) value.toInt().toString() else value.toString()

        private fun of(vararg bands: Triple<Float, Int, String>) =
            TrafficScale(bands.map { (lower, rgb, label) -> Band(lower, rgb, label) })

        val congestion = ranges(0f, 1.25f, 1.6f, 2.2f, 3f, 5f)
        val flow = ranges(0f, 6f, 12f, 20f, 35f, 60f)
        val usage = of(
            Triple(0f, 0xadb5bd, "Empty"), Triple(1f, 0x4dabf7, "1–2"), Triple(3f, 0x845ef7, "3–5"),
            Triple(6f, 0xf06595, "6+"))
        // The states of `FreightLayer`, in the same order. A value of 0 or
        // less says why nothing flows on a link.
        val logistics = of(
            Triple(-3f, 0xbd254a, "No route"), Triple(-2.5f, 0x868e96, "Buyer full"), Triple(-1.5f, 0xb4babb, "Could supply"),
            Triple(-0.5f, 0x4dabf7, "On the way"), Triple(LEAST, 0xee4a3c, "Poor"), Triple(0.3f, 0xffd43b, "Delayed"),
            Triple(0.7f, 0x51cf66, "Flowing"))
        val demand = of(Triple(0f, 0xff665e, "No link"), Triple(1f, 0xffc64a, "1 change"), Triple(2f, 0x24d4b0, "Direct"))
        val live = of(Triple(0f, 0x4bddb1, "Walking"), Triple(1f, 0xff924d, "Driving"), Triple(2f, 0x9676ff, "On bus"))
        val access = of(Triple(-1f, 0xb4babb, "Unknown"), Triple(0f, 0x51cf66, "Has route"), Triple(1f, 0xee4a3c, "Blocked"))
        val penalty = of(
            Triple(-1f, 0xb4babb, "N/A"), Triple(0f, 0x51cf66, "None"), Triple(LEAST, 0xffd43b, "<10%"),
            Triple(0.1f, 0xee4a3c, "≥10%"))
        val mood = of(Triple(0f, 0xee4a3c, "Bored"), Triple(0.4f, 0xffd43b, "All right"), Triple(0.7f, 0x8fe07a, "Happy"))
    }
}

// What the map can show over the roads and plots. Ported from the iOS
// MapLayer, with the words its layer picker shows.
enum class MapLayer(val title: String, val measure: String, val unit: String) {
    CONGESTION("Congestion", "Travel time vs free flow (×)", "road"),
    FLOW("Traffic flow", "Delay per lane (s)", "lane"),
    USAGE("Lane usage", "Vehicles per lane", "lane"),
    LOGISTICS("Logistics", "Freight supply", "link"),
    DEMAND("Bus demand", "Estimated reach", "worker"),
    LIVE("Bus demand", "Commuting now", "worker"),
    ACCESS("Trip access", "Routes for needed trips", "plot"),
    NOISE("Noise", "Penalty", "plot"),
    AIR("Air pollution", "Penalty", "plot"),
    MOOD("Happiness", "Resident mood", "home");

    // The field that this layer lays over the ground, or null.
    val field: FieldMode? get() = if (this == NOISE) FieldMode.NOISE else if (this == AIR) FieldMode.AIR else null

    // What a finger held still on the map reads while this layer shows.
    val reading: ReadingLayer
        get() = when (this) {
            CONGESTION -> ReadingLayer.CONGESTION
            FLOW -> ReadingLayer.TRAFFIC
            USAGE -> ReadingLayer.USAGE
            LOGISTICS -> ReadingLayer.LOGISTICS
            DEMAND, LIVE -> ReadingLayer.DEMAND
            ACCESS -> ReadingLayer.ACCESS
            NOISE -> ReadingLayer.NOISE
            AIR -> ReadingLayer.AIR
            MOOD -> ReadingLayer.MOOD
        }

    val isDemand: Boolean get() = this == DEMAND || this == LIVE

    // Keep lanes current every step. Survey the whole town every ten
    // steps, including when a fast batch crosses the boundary.
    fun needsRefresh(from: ULong, to: ULong): Boolean = when (this) {
        CONGESTION, FLOW, USAGE -> true
        else -> from / 10u != to / 10u
    }

    val scale: TrafficScale
        get() = when (this) {
            CONGESTION -> TrafficScale.congestion
            FLOW -> TrafficScale.flow
            USAGE -> TrafficScale.usage
            LOGISTICS -> TrafficScale.logistics
            DEMAND -> TrafficScale.demand
            LIVE -> TrafficScale.live
            ACCESS -> TrafficScale.access
            NOISE, AIR -> TrafficScale.penalty
            MOOD -> TrafficScale.mood
        }
}

// The layer that a number of the town overview shows. No number leads to
// the layers that are left out.
val ReadingLayer.mapLayer: MapLayer?
    get() = when (this) {
        ReadingLayer.MOOD -> MapLayer.MOOD
        ReadingLayer.TRAFFIC -> MapLayer.FLOW
        ReadingLayer.USAGE -> MapLayer.USAGE
        ReadingLayer.ACCESS -> MapLayer.ACCESS
        else -> null
    }
