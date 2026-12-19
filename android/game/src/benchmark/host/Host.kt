package com.playroadwright.benchmark

import com.playroadwright.game.Camera
import com.playroadwright.game.VehiclePose
import com.sun.jna.Library
import com.sun.jna.Memory
import com.sun.jna.Native
import java.io.File
import java.lang.management.ManagementFactory
import java.nio.file.Files
import kotlin.system.exitProcess
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import uniffi.roadwright_native.Status

// Runs the benchmark on this machine's JVM. scripts/android.sh benchmark
// starts it with the town and the file for the samples.
fun main(arguments: Array<String>) {
    val (town, output) = arguments
    val root = Files.createTempDirectory("roadwright-benchmark").toFile()
    val results = try {
        runBlocking { Benchmark(Host, root, ::PoseLayer, ::println).run(File(town).readBytes()) }
    } catch (failure: BenchmarkError) {
        System.err.println(failure.message)
        exitProcess(1)
    } finally {
        root.deleteRecursively()
    }
    File(output).apply { parentFile.mkdirs() }.writeText(results.json().toString())
}

private object Host : Machine {
    private val threads = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean

    override fun cpuNanos() = threads.currentThreadCpuTime

    override fun allocatedBytes() = threads.currentThreadAllocatedBytes

    override fun peakMiB(): Double {
        val usage = Memory(256).apply { clear() }
        check(libc.getrusage(0, usage) == 0)
        // After two times of 16 bytes. macOS counts bytes, Linux KiB.
        val peak = usage.getLong(32).toDouble()
        return if (System.getProperty("os.name").startsWith("Mac")) peak / 1_048_576 else peak / 1024
    }

    override fun load() = ManagementFactory.getOperatingSystemMXBean().systemLoadAverage

    override fun collections(): Pair<Long, Long> {
        val collectors = ManagementFactory.getGarbageCollectorMXBeans()
        return collectors.sumOf { it.collectionCount } to collectors.sumOf { it.collectionTime }
    }

    private interface C : Library {
        fun getrusage(who: Int, usage: Memory): Int
    }

    private val libc = Native.load("c", C::class.java)
}

// The part of TrafficView that is plain Kotlin: unbox the lists once per
// step, then place every vehicle every frame. A JVM has no Android canvas,
// so nothing is painted. Only a phone can time that.
private class PoseLayer : Layer {
    override val width = 390f
    override val height = 844f
    private var status: Status? = null
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lamps = FloatArray(0)
    private val pose = VehiclePose()
    private var visible = 0

    override fun draw(status: Status, camera: Camera, blend: Float) {
        if (this.status !== status) {
            this.status = status
            positions = status.positions.toFloatArray()
            motion = status.motion.toFloatArray()
            lamps = status.lamps.toFloatArray()
        }
        // What the screen shows, with the margin VehicleLayer keeps.
        val halfWidth = width / 2 / camera.zoom + 10
        val halfHeight = height / 2 / camera.zoom + 10
        visible = 0
        for (i in 0..positions.size - VehiclePose.STRIDE step VehiclePose.STRIDE) {
            pose.place(positions, motion, i, blend)
            if (pose.x in camera.x - halfWidth..camera.x + halfWidth &&
                pose.y in camera.y - halfHeight..camera.y + halfHeight
            ) {
                visible += 1
            }
        }
    }

    override fun check() {
        if (visible == 0) throw BenchmarkError("No vehicle in view")
    }
}

private fun Results.json() = buildJsonObject {
    fun Map<String, Samples>.json() = JsonObject(mapValues { (_, it) -> JsonArray(it.values.map(::JsonPrimitive)) })
    put(
        "phases",
        JsonArray(
            phases.map {
                buildJsonObject {
                    put("speed", it.speed.title)
                    put("startTick", it.startTick.toLong())
                    put("startVehicles", it.startVehicles.toLong())
                    put("endVehicles", it.endVehicles.toLong())
                    put("load", it.load)
                    put("ticks", it.ticks)
                    put("seconds", it.seconds)
                    put("peakMiB", it.peakMiB)
                    put("missedRefreshes", it.missedRefreshes)
                    put("catchUpTicks", it.catchUpTicks)
                    put("openMs", it.openMs)
                    put("collections", it.collections)
                    put("collectionMs", it.collectionMs)
                    put("samples", it.samples.json())
                }
            },
        ),
    )
    put(
        "lists",
        JsonArray(
            lists.map {
                buildJsonObject {
                    put("label", it.label)
                    put("vehicles", it.vehicles.toLong())
                    put("floats", it.floats)
                    put("mapFloats", it.mapFloats)
                    put("samples", it.samples.json())
                }
            },
        ),
    )
}
