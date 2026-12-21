package com.playroadwright.game.towns

import java.text.BreakIterator

enum class ClassicMap(val title: String) {
    HAMLET("Hamlet"),
    RIVER("River crossing"),
    FREIGHT("Freight district"),
    PEAK("Morning peak");

    // The name Rust knows the scenario by.
    val scenario: String get() = name.lowercase()
}

sealed interface StartMap {
    data class Seed(val seed: UInt) : StartMap
    data class Classic(val map: ClassicMap) : StartMap

    val title: String
        get() = when (this) {
            is Seed -> "Map $seed"
            is Classic -> map.title
        }

    fun suggestedName(slots: List<Slot>): String = slots.suggestedName(title)

    companion object {
        fun fromSeedText(text: String): StartMap? {
            val digits = text.trim()
            if (!digits.all { it in '0'..'9' }) return null
            return digits.toUIntOrNull()?.let(::Seed)
        }
    }
}

fun List<Slot>.containsName(title: String) = any { it.title.lowercase() == title.lowercase() }

fun List<Slot>.suggestedName(title: String, copy: Boolean = false): String {
    val used = map { it.title.lowercase() }.toSet()
    var number = 1
    while (true) {
        val suffix = (if (copy) " copy" else "") + (if (number == 1) "" else " $number")
        var base = title
        // Drop whole characters as a reader sees them. Half a flag is not a name.
        val characters = BreakIterator.getCharacterInstance()
        while (base.length + suffix.length > Town.NAME_LIMIT) {
            characters.setText(base)
            characters.last()
            base = base.substring(0, characters.previous())
        }
        val candidate = base + suffix
        if (candidate.lowercase() !in used) return candidate
        number += 1
    }
}
