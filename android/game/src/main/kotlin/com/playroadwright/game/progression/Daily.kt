package com.playroadwright.game.progression

import com.playroadwright.game.accounts.tenths
import java.util.UUID
import kotlin.math.roundToInt
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.DayReport
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.JunctionDelay

// The day report and the commute comparison. Rust writes the words of the
// day, as the web's day card shows them.

// The number of cars held up is the time drivers lose each minute, over 60.
val JunctionDelay.words: String
    get() {
        val cars = (lost / 60).roundToInt()
        return "$cars ${if (cars == 1) "car" else "cars"} held up"
    }

// The report that shows above the bar at midnight, for 15 seconds of play.
data class DailyNotice(
    val report: DayReport,
    // The roads the report was made on.
    val revision: UInt,
    val remaining: Duration = 15.seconds,
    val id: UUID = UUID.randomUUID(),
    // TalkBack has read it. It reads a report once, as iOS announces it.
    val announced: Boolean = false,
)

// Whether the commute banner waits for enough repeat commuters, shows a
// comparison, or was closed until the next road edit or another town.
sealed interface CommuteFeedback {
    data object Waiting : CommuteFeedback

    data class Showing(val sample: CommuteSample, val edits: UInt = 0u) : CommuteFeedback

    // Closed by the player after this many road edits.
    data class Dismissed(val edits: UInt) : CommuteFeedback

    fun close(): CommuteFeedback = if (this is Showing) Dismissed(edits) else this

    fun needsSample(previous: ULong, tick: ULong): Boolean {
        // Edits send a zero-step frame. Stop polling after dismissal.
        if (previous == tick) return true
        if (this is Dismissed) return false
        return previous / 60u != tick / 60u
    }

    // `edits` counts the road edits. Only a new one brings a closed
    // comparison back: one without matches may have lost its people.
    fun receive(sample: CommuteSample?, edits: UInt): CommuteFeedback = when {
        this is Dismissed && this.edits == edits -> this
        sample != null && sample.count >= 3u -> Showing(sample, edits)
        else -> Waiting
    }
}

// The commutes since the last road edit. A made-up town compares the
// people of its road report.
internal fun Game.comparison(): CommuteSample? =
    if (generatedPlay()) roadReport()?.repair?.let { CommuteSample(it.matched, it.before, it.after, it.faster) }
    else commuteSample()

val CommuteSample.averages: String
    get() = "Average ${tenths(before)} s before · ${tenths(after)} s after"
