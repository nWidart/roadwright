package com.playroadwright.game

import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.TimeSource
import kotlinx.coroutines.delay

// A point on a clock that never jumps. A test adds to one to move time.
typealias Moment = TimeSource.Monotonic.ValueTimeMark

// What the play loop waits with. It gets the next deadline and answers
// with the time it woke.
typealias Wait = suspend (Moment) -> Moment

class Playback private constructor(speed: Speed, deadline: Moment) {
    constructor(start: Moment = now(), speed: Speed = Speed.NORMAL) : this(speed, start + speed.step)

    // Match the web clock. Each Rust tick still simulates 100 ms.
    enum class Speed(val rate: Int, val title: String) {
        NORMAL(2, "Normal"),
        FAST(4, "Fast"),
        FASTEST(8, "Fastest");

        val step: Duration get() = 100.milliseconds / rate

        val next: Speed get() = entries[(ordinal + 1) % entries.size]
    }

    var speed = speed
        private set
    var deadline = deadline
        private set

    fun copy() = Playback(speed, deadline)

    override fun equals(other: Any?) = other is Playback && speed == other.speed && deadline == other.deadline

    override fun hashCode() = 31 * speed.hashCode() + deadline.hashCode()

    // Keep the part of the current tick already played at the old speed.
    fun changeSpeed(to: Speed, at: Moment = now()) {
        val remaining = maxOf(0.0, (deadline - at) / speed.step)
        speed = to
        deadline = at + to.step * remaining
    }

    fun steps(at: Moment, tick: ULong): Int {
        // Count from the previous deadline so work and late wakeups don't slow the clock.
        // After a stall, keep at most three steps and discard the rest of the delay.
        val step = speed.step
        val maxBatch = 3
        if (at - deadline >= step * maxBatch) {
            deadline = at - step * (maxBatch - 1)
        }
        // Stop at the next save. Any remaining steps are due immediately afterwards.
        val untilSave = SAVE_INTERVAL - tick % SAVE_INTERVAL
        var count = 0
        while (deadline <= at && count.toULong() < untilSave) {
            deadline += step
            count += 1
        }
        return count
    }

    companion object {
        const val SAVE_INTERVAL: ULong = 100u

        fun now(): Moment = TimeSource.Monotonic.markNow()

        // Draw the last completed step until the next is due. Never predict
        // motion past the end of a step if the worker is busy.
        fun blend(at: Moment, until: Moment?, speed: Speed = Speed.NORMAL): Float {
            if (until == null) return 1f
            return (1 - (until - at) / speed.step).coerceIn(0.0, 1.0).toFloat()
        }

        suspend fun wait(until: Moment): Moment {
            delay(until - now())
            return now()
        }
    }
}
