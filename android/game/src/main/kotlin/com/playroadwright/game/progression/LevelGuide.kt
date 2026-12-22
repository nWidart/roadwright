package com.playroadwright.game.progression

import com.playroadwright.game.accounts.dollars
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.LevelUpWindow
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.TownProgress

// A level just reached, with what its window says.
data class LevelUp(val reward: LevelReward, val window: LevelUpWindow)

// The short line beside the level button. A made-up town has its next
// step in a card of its own, so it says how many goals are met.
val TownProgress.mapHint: String?
    get() {
        val mission = mission ?: return null
        val objective = objective ?: return card?.let { it.crossing.ifEmpty { it.summary } }
        val goal = mission.challenge
        if (level == 1u && objective.action == NextStep.Run && goal != null && !goal.done && goal.tally.isNotEmpty()) {
            val arrived = if (scenario == "river") " arrived" else ""
            return "${objective.hint} · ${goal.tally}$arrived"
        }
        if (objective.action == NextStep.Run && mission.unplaced == 0u && mission.completed < mission.total) {
            return "${objective.hint} · ${mission.completed}/${mission.total} buildings"
        }
        if (objective.action is NextStep.Place) {
            return "${objective.hint} · ${mission.total - mission.unplaced}/${mission.total} placed"
        }
        return objective.hint
    }

// What a level gives, in one line.
val LevelReward.summary: String
    get() = listOfNotNull(
        if (money > 0) "+${dollars(money, signed = false)}" else null,
        if (buildings == 1u) "1 building" else "$buildings buildings",
        when {
            tileTokens == 0u -> null
            tileTokens == 1u -> "1 tile token"
            else -> "$tileTokens tile tokens"
        },
    ).joinToString(" · ")
