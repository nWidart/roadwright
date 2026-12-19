package com.playroadwright.benchmark

import com.playroadwright.game.Camera
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Moment
import com.playroadwright.game.Playback
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.Town
import com.playroadwright.game.TownStore
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale
import java.util.UUID
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.roadwright_native.FfiConverterTypeStatus
import uniffi.roadwright_native.FfiConverterTypeTownMap
import uniffi.roadwright_native.Status
import uniffi.roadwright_native.TownMap

// Ports ios/Benchmark/Benchmark.swift: Alderhaven at each speed, at 09:00
// and at 22:00, through the real Session and Worker. It also measures
// what the iOS one does not: the cost of the float lists that UniFFI
// hands Kotlin, against the Rust call that makes them.

// What the machine underneath can tell. A JVM and Android answer differently.
interface Machine {
    // CPU time the calling thread has used.
    fun cpuNanos(): Long

    // Bytes the calling thread has allocated so far.
    fun allocatedBytes(): Long

    // Android only counts allocations when asked, and counting slows it.
    fun countAllocations(on: Boolean) {}

    // The most memory the process has held so far.
    fun peakMiB(): Double

    // The one-minute load average, or NaN where the machine hides it.
    fun load(): Double

    // The garbage collected so far.
    fun garbage(): Garbage
}

// What a runtime tells of its garbage collection so far. Only Android
// tells how long collection blocked the program and how much every thread
// allocated.
data class Garbage(val collections: Long, val ms: Long, val blockingMs: Long? = null, val allocated: Long? = null) {
    operator fun minus(start: Garbage) = Garbage(
        collections - start.collections, ms - start.ms,
        blockingMs?.let { it - (start.blockingMs ?: 0) },
        allocated?.let { it - (start.allocated ?: 0) },
    )
}

// Draws the vehicles of one step, the way TrafficView does every frame,
// on a screen of Benchmark.WIDTH by Benchmark.HEIGHT points.
interface Layer {
    fun draw(status: Status, camera: Camera, blend: Float)

    // Culling the whole town by accident would make the draw times look great.
    fun check()
}

class BenchmarkError(message: String) : Exception(message)

// The lists of the last step as plain floats. Like TrafficView, copy them
// once per step and draw every frame from the copies.
class StepFloats {
    private var status: Status? = null
    var positions = FloatArray(0)
        private set
    var motion = FloatArray(0)
        private set
    var lamps = FloatArray(0)
        private set

    fun update(next: Status) {
        if (status === next) return
        status = next
        positions = next.positions.toFloatArray()
        motion = next.motion.toFloatArray()
        lamps = next.lamps.toFloatArray()
    }
}

class Phase(val speed: Playback.Speed, val startTick: ULong, val startVehicles: UInt, val load: Double) {
    var endVehicles = 0u
    var ticks = 0
    var seconds = 0.0
    var peakMiB = 0.0
    var missedRefreshes = 0
    var catchUpTicks = 0
    var openMs = 0.0
    // Over the same time as `seconds`. On Android `ms` is the time the
    // collector worked, mostly on another thread, not how long it paused.
    var garbage = Garbage(0, 0)
    val pausedVehicleMs = Samples()
    val vehicleMs = Samples()
    val intervalMs = Samples()
    val replayCpuMs = Samples()
    val replayWallMs = Samples()
    val singleTickMs = Samples()
    val catchUpBatchMs = Samples()
    val autosaveBatchMs = Samples()
    val mainDelayMs = Samples()
    val inputMs = Samples()

    val samples: Map<String, Samples>
        get() = mapOf(
            "pausedVehicleMs" to pausedVehicleMs, "vehicleMs" to vehicleMs, "intervalMs" to intervalMs,
            "replayCpuMs" to replayCpuMs, "replayWallMs" to replayWallMs, "singleTickMs" to singleTickMs,
            "catchUpBatchMs" to catchUpBatchMs, "autosaveBatchMs" to autosaveBatchMs,
            "mainDelayMs" to mainDelayMs, "inputMs" to inputMs,
        )

    fun report(print: (String) -> Unit) {
        val tickMs = speed.step.inWholeMicroseconds / 1000.0
        print(
            "${speed.title}, tick $startTick, $startVehicles → $endVehicles vehicles, " +
                "%.2f ticks/s, %.1f MiB peak, %.1f ms open, ".format(Locale.ROOT, ticks / seconds, peakMiB, openMs) +
                if (load.isNaN()) "load not known" else "%.1f load".format(Locale.ROOT, load),
        )
        print("  $catchUpTicks catch-up ticks, $missedRefreshes missed host refreshes")
        val blocking = garbage.blockingMs?.let { ", $it ms blocking" } ?: ""
        val allocated = garbage.allocated?.let { ", %.1f MiB allocated".format(Locale.ROOT, it / 1_048_576.0) } ?: ""
        print(
            "  ${garbage.collections} collections, ${garbage.ms} ms collecting, " +
                "%.1f%% of the phase".format(Locale.ROOT, garbage.ms / 10.0 / seconds) + blocking + allocated,
        )
        replayCpuMs.report("Replay tick CPU", tickMs, print)
        replayWallMs.report("Replay tick elapsed", tickMs, print)
        singleTickMs.report("Live single tick", tickMs, print)
        catchUpBatchMs.report("Catch-up batch", tickMs, print)
        autosaveBatchMs.report("Batch with autosave", tickMs, print)
        pausedVehicleMs.report("Paused vehicle redraw", 1000.0 / 60, print)
        vehicleMs.report("Live vehicle draw", 1000.0 / 60, print)
        intervalMs.report("Host frame interval", 1000.0 / 30, print)
        mainDelayMs.report("Input wake delay", 50.0, print)
        inputMs.report("Input through the queue", 50.0, print)
    }
}

// What turning the bridge's answer into Kotlin costs, for one town. A step
// is `Game.advance`: Rust steps the town and writes its answer as bytes,
// then the generated Kotlin reads them into a Status. `lift` measures only
// that reading, on the same bytes, and `copy` the unboxing that TrafficView
// does once per step. `packed` reads the same floats from bytes straight
// into float arrays: what Kotlin would pay with packed lists. The map is
// the same, once per change of the town.
class Lists(val label: String) {
    // For each measured step.
    val vehicles = Samples()
    val floats = Samples()
    val advanceMs = Samples()
    val advanceKiB = Samples()
    val liftMs = Samples()
    val liftKiB = Samples()
    val copyMs = Samples()
    val copyKiB = Samples()
    val packedMs = Samples()
    val packedKiB = Samples()
    var mapFloats = 0
    val mapMs = Samples()
    val mapKiB = Samples()
    val mapLiftMs = Samples()
    val mapLiftKiB = Samples()
    val pathsMs = Samples()
    val pathsKiB = Samples()

    val samples: Map<String, Samples>
        get() = mapOf(
            "vehicles" to vehicles, "floats" to floats, "advanceMs" to advanceMs, "advanceKiB" to advanceKiB, "liftMs" to liftMs, "liftKiB" to liftKiB,
            "copyMs" to copyMs, "copyKiB" to copyKiB, "packedMs" to packedMs, "packedKiB" to packedKiB,
            "mapMs" to mapMs, "mapKiB" to mapKiB, "mapLiftMs" to mapLiftMs, "mapLiftKiB" to mapLiftKiB,
            "pathsMs" to pathsMs, "pathsKiB" to pathsKiB,
        )

    fun report(print: (String) -> Unit) {
        print(
            "$label, %.0f vehicles and %.0f floats in the three status lists at p50, %d floats in the map"
                .format(Locale.ROOT, vehicles.percentile(50), floats.percentile(50), mapFloats),
        )
        advanceMs.report("Step, whole call", "ms", print)
        advanceKiB.report("Step, whole call", "KiB", print)
        liftMs.report("Step, reading the Status", "ms", print)
        liftKiB.report("Step, reading the Status", "KiB", print)
        copyMs.report("Step, unboxing three lists", "ms", print)
        copyKiB.report("Step, unboxing three lists", "KiB", print)
        packedMs.report("Step, packed lists instead", "ms", print)
        packedKiB.report("Step, packed lists instead", "KiB", print)
        mapMs.report("Map, whole call", "ms", print)
        mapKiB.report("Map, whole call", "KiB", print)
        mapLiftMs.report("Map, reading the TownMap", "ms", print)
        mapLiftKiB.report("Map, reading the TownMap", "KiB", print)
        pathsMs.report("Map, MapPaths", "ms", print)
        pathsKiB.report("Map, MapPaths", "KiB", print)
    }
}

class Results(val phases: List<Phase>, val lists: List<Lists>)

class Benchmark(
    private val machine: Machine,
    private val root: java.io.File,
    private val layer: () -> Layer,
    private val print: (String) -> Unit,
) {
    private class Stop : Exception()

    companion object {
        // A phone screen in points, as the iOS benchmark uses.
        const val WIDTH = 390f
        const val HEIGHT = 844f
    }

    suspend fun run(source: ByteArray): Results {
        checkMeasurements()
        val store = TownStore(root)
        // Advance the original fixture, never a player's local slot.
        val evening = prepareEvening(source)
        val phases = mutableListOf<Phase>()
        for (speed in Playback.Speed.entries) {
            for (fixture in listOf(source, evening)) {
                val phase = play(fixture, store, speed)
                phase.report(print)
                phases += phase
            }
        }
        val lists = listOf(measureLists("Morning", source), measureLists("Evening", evening))
        lists.forEach { it.report(print) }
        return Results(phases, lists)
    }

    private fun prepareEvening(source: ByteArray): ByteArray {
        val town = Town.open(UUID.randomUUID(), source)
        return town.game.use {
            it.advance(1300u)
            town.export()
        }
    }

    private suspend fun play(source: ByteArray, store: TownStore, speed: Playback.Speed): Phase {
        // The session runs on this thread, as the app's runs on the main one.
        val scope = CoroutineScope(currentCoroutineContext() + Job())
        try {
            return play(source, store, speed, scope)
        } finally {
            scope.cancel()
        }
    }

    private suspend fun play(source: ByteArray, store: TownStore, speed: Playback.Speed, scope: CoroutineScope): Phase {
        val session = Session(store, scope)
        val opening = Playback.now()
        session.load(Source.Import(source))
        session.waitForInput()
        val initial = session.status
        val map = session.map
        if (initial == null || map == null) throw BenchmarkError(session.error ?: "Could not open the fixture")
        val result = Phase(speed, initial.tick, initial.vehicles, machine.load())
        result.openMs = opening.elapsedNow().inWholeNanoseconds / 1e6
        val layer = layer()
        val tile = map.snapshot.tiles
        val camera = Camera(tile[1].toDouble(), tile[2].toDouble(), WIDTH / tile[3].toDouble())
        print("  ${initial.clock}, ${initial.people} people, ${map.snapshot.buildings.size / 6} buildings")
        repeat(60) {
            val start = Playback.now()
            layer.draw(initial, camera, 1f)
            result.pausedVehicleMs.record(start)
        }
        layer.check()
        session.play(speed)
        val garbage = machine.garbage()
        val start = Playback.now()
        val frames = scope.launch {
            val clock = FrameClock(start)
            var previous: Moment? = null
            while (session.playing) {
                delay(clock.next - Playback.now())
                if (!session.playing) break
                val now = Playback.now()
                previous?.let { result.intervalMs.values += (now - it).inWholeNanoseconds / 1e6 }
                previous = now
                layer.draw(session.status!!, camera, session.trafficBlend())
                result.vehicleMs.record(now)
                clock.advance(Playback.now())
            }
            result.missedRefreshes = clock.missed
        }
        // Sample at a different frequency from ticks and refreshes. Include
        // delays on the session's thread and the wait for the queue. Kotlin
        // has no queued cancel yet, so this waits for whatever is queued.
        val inputs = scope.launch {
            while (session.playing) {
                val due = Playback.now() + 137.milliseconds
                delay(due - Playback.now())
                if (!session.playing) break
                result.mainDelayMs.record(due)
                session.cancelTouch()
                session.waitForInput()
                result.inputMs.record(due)
            }
        }

        var last = initial.tick
        var wake: Moment? = null
        session.play { deadline ->
            val tick = session.status!!.tick
            val woke = wake
            if (woke != null && tick > last) {
                result.catchUpTicks += (tick - last).toInt() - 1
                when {
                    tick % Playback.SAVE_INTERVAL == 0uL -> result.autosaveBatchMs.record(woke)
                    tick == last + 1u -> result.singleTickMs.record(woke)
                    else -> result.catchUpBatchMs.record(woke)
                }
            }
            if (tick >= initial.tick + 200u) {
                session.playing = false
                throw Stop()
            }
            last = tick
            Playback.wait(deadline).also { wake = it }
        }
        result.seconds = start.elapsedNow().inWholeNanoseconds / 1e9
        result.garbage = machine.garbage() - garbage
        frames.join()
        inputs.join()
        session.error?.let { throw BenchmarkError(it) }
        val end = session.status!!
        result.endVehicles = end.vehicles
        result.ticks = (end.tick - initial.tick).toInt()
        result.peakMiB = machine.peakMiB()
        // Close the towns opened here to check the autosave and replay it,
        // so their Rust memory does not wait for a collection and count in
        // a later phase's peak. The session's own town is left to the
        // collector, as the app leaves it.
        val saved = store.resume()?.game ?: throw BenchmarkError("No autosave")
        saved.use {
            if (result.ticks != 200 || result.autosaveBatchMs.values.size != 2 || !session.saved ||
                result.inputMs.values.isEmpty() || result.intervalMs.values.isEmpty() ||
                saved.advance(0u).tick != end.tick
            ) {
                throw BenchmarkError("Incomplete samples or autosave")
            }
            // Repeat these exact ticks without the screen, saves or sleeps.
            // CPU time leaves out the time the system spent on other threads.
            Town.open(UUID.randomUUID(), source).game.use { replay ->
                repeat(result.ticks) {
                    val time = Playback.now()
                    val cpu = machine.cpuNanos()
                    replay.advance(1u)
                    result.replayCpuMs.values += (machine.cpuNanos() - cpu) / 1e6
                    result.replayWallMs.record(time)
                }
                if (!replay.save().contentEquals(saved.save())) {
                    throw BenchmarkError("The live autosave and replay disagree")
                }
            }
        }
        return result
    }

    private fun measureLists(label: String, source: ByteArray): Lists {
        val result = Lists(label)
        var sink = 0
        // Android counts allocations only when asked, and counting slows
        // it down. So one pass is timed and another is counted. Rust plays
        // the same town the same way, so both passes see the same steps.
        for (counting in listOf(false, true)) {
            fun <T> measure(time: Samples, kib: Samples, work: () -> T): T {
                val start = Playback.now()
                val bytes = machine.allocatedBytes()
                val value = work()
                if (counting) kib.values += (machine.allocatedBytes() - bytes) / 1024.0 else time.record(start)
                return value
            }
            Town.open(UUID.randomUUID(), source).game.use { game ->
                // Let the JIT compile the reading code before measuring it.
                repeat(50) {
                    val status = game.advance(1u)
                    sink += FfiConverterTypeStatus.lift(FfiConverterTypeStatus.lower(status)).positions.size
                    sink += status.lists().sumOf { packed(encode(it)).size }
                }
                machine.countAllocations(counting)
                try {
                    repeat(100) {
                        val status = measure(result.advanceMs, result.advanceKiB) { game.advance(1u) }
                        val answer = FfiConverterTypeStatus.lower(status)
                        val lifted = measure(result.liftMs, result.liftKiB) { FfiConverterTypeStatus.lift(answer) }
                        sink += measure(result.copyMs, result.copyKiB) {
                            lifted.lists().map { it.toFloatArray() }
                        }.sumOf { it.size }
                        val encoded = lifted.lists().map(::encode)
                        sink += measure(result.packedMs, result.packedKiB) { encoded.map(::packed) }.sumOf { it.size }
                        if (!counting) {
                            result.vehicles.values += status.vehicles.toDouble()
                            result.floats.values += status.lists().sumOf { it.size }.toDouble()
                        }
                    }
                    repeat(13) { round ->
                        // The first three rounds warm the JIT up.
                        fun kept(samples: Samples) = if (round >= 3) samples else Samples()
                        val map = measure(kept(result.mapMs), kept(result.mapKiB)) { game.map() }
                        val answer = FfiConverterTypeTownMap.lower(map)
                        val lifted = measure(kept(result.mapLiftMs), kept(result.mapLiftKiB)) {
                            FfiConverterTypeTownMap.lift(answer)
                        }
                        sink += measure(kept(result.pathsMs), kept(result.pathsKiB)) { MapPaths(lifted) }.roads.size
                        result.mapFloats = lifted.floats()
                    }
                } finally {
                    machine.countAllocations(false)
                }
            }
        }
        if (sink == 0) throw BenchmarkError("Measured nothing")
        return result
    }

    private fun Status.lists() = listOf(positions, motion, lamps)

    private fun TownMap.floats() =
        listOf(terrain, roads, bridges, markings, buildings, trees, tiles, signs).sumOf { it.size } +
            rampKerbs.sumOf { it.points.size }

    // The floats as Rust would send them packed: little-endian bytes.
    private fun encode(values: List<Float>): ByteArray {
        val buffer = ByteBuffer.allocate(values.size * 4).order(ByteOrder.LITTLE_ENDIAN)
        values.forEach(buffer::putFloat)
        return buffer.array()
    }

    // What Kotlin would do with them: copy the bytes out of the answer,
    // then read them as floats.
    private fun packed(answer: ByteArray): FloatArray {
        val floats = FloatArray(answer.size / 4)
        ByteBuffer.wrap(answer.copyOf()).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(floats)
        return floats
    }

}
