package com.playroadwright.benchmark

import com.playroadwright.game.playback.Moment
import com.playroadwright.game.playback.Playback
import java.util.Locale
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

// Ports ios/Benchmark/Measurements.swift. This folder is plain Kotlin, so
// the same files run on this machine and inside the app on a phone.

class Samples {
    val values = mutableListOf<Double>()

    fun record(since: Moment) {
        values += since.elapsedNow().inWholeNanoseconds / 1e6
    }

    fun percentile(percent: Int): Double = values.sorted()[(values.size * percent + 99) / 100 - 1]

    fun over(budget: Double) = values.count { it > budget }

    // These percentiles, as "1.00/2.00/3.00". 100 is the largest value.
    fun times(vararg percents: Int) = percents.joinToString("/") { "%.2f".format(Locale.ROOT, percentile(it)) }

    fun report(label: String, budget: Double, print: (String) -> Unit) {
        if (values.isEmpty()) return
        val times = times(50, 95, 99, 100)
        val limit = "%.2f".format(Locale.ROOT, budget)
        print("  $label ms, p50/p95/p99/max $times over $limit ${over(budget)}/${values.size}")
    }

    // For amounts that have no budget, such as bytes.
    fun report(label: String, unit: String, print: (String) -> Unit) {
        if (values.isEmpty()) return
        val amounts = times(50, 95, 100)
        print("  $label $unit, p50/p95/max $amounts")
    }
}

class FrameClock(start: Moment) {
    var next: Moment = start
        private set
    var missed = 0
        private set

    // When drawing slips, skip the missed refreshes instead of bursting to catch up.
    fun advance(now: Moment) {
        next += PERIOD
        while (next <= now) {
            next += PERIOD
            missed += 1
        }
    }

    companion object {
        val PERIOD = 1.seconds / 60
    }
}

// Run before a benchmark. These checks use fixed inputs, never machine speed.
fun checkMeasurements() {
    val samples = Samples().apply { values += (1..100).reversed().map(Int::toDouble) }
    check(samples.percentile(50) == 50.0 && samples.percentile(95) == 95.0)
    check(samples.percentile(99) == 99.0 && samples.percentile(100) == 100.0)
    check(samples.over(50.0) == 50)
    check(Samples().apply { values += 7.0 }.percentile(95) == 7.0)

    val start = Playback.now()
    val clock = FrameClock(start)
    clock.advance(start)
    check(clock.missed == 0 && clock.next > start)
    clock.advance(start + 55.milliseconds)
    check(clock.missed == 2 && clock.next > start + 66.milliseconds)
    check(clock.next < start + 67.milliseconds)
}
