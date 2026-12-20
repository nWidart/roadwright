package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertEquals

// Not in the Swift checks: every street() call opens the iOS street bar,
// whose change plays the choose sound, also when it was open already.
class StreetChoiceCheck {
    @Test
    fun `Picking another road plays the choose sound`() = checking {
        val session = session(store("Choose"))
        session.load(Source.Import(river))
        session.settle()
        val cues = mutableListOf<Cue>()
        session.cue = { cues += it }
        session.street()
        session.street(StreetTool.roads.first { it.oneWay && it.level <= 1u })
        session.settle()
        assertEquals(listOf(Cue.CHOOSE, Cue.CHOOSE), cues)
    }
}
