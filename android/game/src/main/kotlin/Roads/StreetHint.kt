package com.playroadwright.game

// One line of words above the tool bar. A refused one shows in red.
data class Hint(val text: String, val refused: Boolean = false)

private val Session.streetHint: String
    get() {
        target?.let { return if (it.allowed && !it.snapped && it.guides.isNotEmpty()) "Aligned" else it.note }
        if (options.flipped) return "Traffic runs back towards the start"
        if (road.oneWay) return "Draw in the direction of traffic"
        if (road.group == 2u) return "Tap the start · Drag to bend"
        return "Drag to build or tap both ends · Hold to aim"
    }

// What the street tool says: the price of the preview, why it refused, or
// how to start. Nothing once a pin is down and the finger is away.
val Session.streetFeedback: Hint?
    get() {
        if (!drawing || start != null && preview == null && notice == null) return null
        preview?.let { draft ->
            val roads = if (options.assisted) map?.snapshot?.roads.orEmpty() else emptyList()
            val text = draft.feedback(roads)
            return if (draft.allowed) Hint("$text · ${dollars(draft.cost, signed = false)}") else Hint(text, true)
        }
        notice?.let { return Hint(it) }
        val level = target?.level ?: options.level
        return Hint((if (level > 0) RoadOptions.name(level) + " · " else "") + streetHint)
    }
