package com.playroadwright.game.progression

import com.playroadwright.game.accounts.dollars
import uniffi.roadwright_native.LevelReward
import uniffi.roadwright_native.NextStep
import uniffi.roadwright_native.TownProgress

// A row of the goals. Keep the reason, not a row number or a position
// from an earlier tick. Ported from the iOS LevelGuide.
sealed interface MissionGoal {
    data object Placement : MissionGoal
    data object Trips : MissionGoal
    data object Challenge : MissionGoal
    data object Flow : MissionGoal
    data object Satisfaction : MissionGoal
    data class Waiting(val reason: String) : MissionGoal
    data class Penalty(val reason: String) : MissionGoal

    // The row is about people at a building, not the building itself.
    val showPeople: Boolean
        get() = this is Waiting && reason in listOf("Trip underway", "Waiting for a gap", "Waiting for a shift")
}

val TownProgress.trafficBlocked: Boolean
    get() {
        val mission = mission ?: return false
        val flow = mission.flow ?: return false
        return flow < mission.targetFlow || (level == 4u && mission.challenge?.done == false)
    }

// Where a goal's button leads, or null when it leads nowhere.
fun TownProgress.step(goal: MissionGoal): NextStep? {
    val mission = mission ?: return null
    return when (goal) {
        MissionGoal.Placement -> mission.unplacedModel?.let { NextStep.Place(it) }
        MissionGoal.Trips -> mission.inactive
        is MissionGoal.Waiting -> mission.waiting.firstOrNull { it.reason == goal.reason }?.action
        is MissionGoal.Penalty -> mission.penalties.firstOrNull { it.reason == goal.reason }?.action
        MissionGoal.Satisfaction -> {
            val score = mission.satisfaction ?: return null
            if (mission.flow != null && score >= mission.targetSatisfaction) return null
            mission.penalties.firstNotNullOfOrNull { it.action }
        }
        MissionGoal.Challenge -> mission.challenge?.action
        MissionGoal.Flow -> {
            val flow = mission.flow ?: return null
            if (flow >= mission.targetFlow) return null
            delays.firstOrNull()?.let { NextStep.Locate(it.x, it.y) }
        }
    }
}

// The short hint beside the level button.
val TownProgress.mapHint: String?
    get() {
        val mission = mission ?: return null
        val objective = objective ?: return null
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
