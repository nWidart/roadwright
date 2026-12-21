package com.playroadwright.game.progression

import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.tenths
import java.util.UUID
import kotlin.math.roundToInt
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.DayResult
import uniffi.roadwright_native.JunctionDelay
import uniffi.roadwright_native.Midnight

// The day report and the commute comparison. Ported from the iOS Daily.

val DayResult.attendance: String
    get() = if (workers == 0u) "Nobody had a shift"
    else "$onTime of $workers ${if (workers == 1u) "worker" else "workers"} on time that day"

val DayResult.payment: String
    get() {
        // Upkeep already excludes the part covered by repair relief.
        if (earned == 0u) return "Free build · No payment"
        val net = dollars(earned.toInt() - upkeep.toInt())
        return if (upkeep == 0u) "$net at midnight" else "$net after ${dollars(upkeep.toInt(), signed = false)} upkeep"
    }

// The number of cars held up is the time drivers lose each minute, over 60.
val JunctionDelay.words: String
    get() {
        val cars = (lost / 60).roundToInt()
        return "$cars ${if (cars == 1) "car" else "cars"} held up"
    }

// Read only the extra lines the web day card shows. Older saves can lack
// either.
@Serializable
private class DayExtras(val midnight: Bill? = null, val last: Accounts.Activity? = null) {
    @Serializable
    class Bill(val relief: Int)

    val summary: String
        get() = listOfNotNull(
            midnight?.relief?.takeIf { it > 0 }?.let { "Repair relief " + dollars(it, signed = false) },
            last?.takeIf { it.fares != 0 || it.funding != 0 || it.costs != 0 }
                ?.let { "Buses " + dollars(it.fares + it.funding - it.costs) },
        ).joinToString(" · ")
}

private val extras = Json { ignoreUnknownKeys = true }

// The report that shows above the bar at midnight, for 15 seconds of play.
data class DailyNotice(
    val result: DayResult,
    val extra: String,
    val revision: UInt,
    val worst: JunctionDelay?,
    val remaining: Duration = 15.seconds,
    val id: UUID = UUID.randomUUID(),
    // TalkBack has read it. It reads a report once, as iOS announces it.
    val announced: Boolean = false,
) {
    constructor(report: Midnight, finances: String) : this(
        report.result,
        runCatching { extras.decodeFromString<DayExtras>(finances).summary }.getOrDefault(""),
        report.revision,
        report.worst,
    )
}

// Whether the commute banner waits for enough repeat commuters, shows a
// comparison, or was closed until another town opens.
sealed interface CommuteFeedback {
    data object Waiting : CommuteFeedback

    data class Showing(val sample: CommuteSample) : CommuteFeedback

    data object Dismissed : CommuteFeedback

    fun needsSample(previous: ULong, tick: ULong): Boolean {
        // Edits send a zero-step frame. Stop polling after dismissal.
        if (previous == tick) return true
        if (this == Dismissed) return false
        return previous / 60u != tick / 60u
    }

    fun receive(sample: CommuteSample?): CommuteFeedback = when {
        // A fresh comparison has no matches until someone repeats a trip.
        sample == null -> Waiting
        this == Dismissed -> Dismissed
        sample.count >= 3u -> Showing(sample)
        else -> Waiting
    }
}

val CommuteSample.averages: String
    get() = "Average ${tenths(before)} s before · ${tenths(after)} s after"
