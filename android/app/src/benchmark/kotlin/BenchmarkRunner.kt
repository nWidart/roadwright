package com.playroadwright

import android.app.Activity
import android.app.Instrumentation
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.PorterDuff
import android.os.Bundle
import android.os.Debug
import android.util.Log
import androidx.core.graphics.createBitmap
import androidx.core.graphics.withScale
import com.playroadwright.benchmark.Benchmark
import com.playroadwright.benchmark.BenchmarkError
import com.playroadwright.benchmark.Layer
import com.playroadwright.benchmark.Machine
import com.playroadwright.game.Camera
import java.io.File
import kotlinx.coroutines.runBlocking
import uniffi.roadwright_native.Status

// Plays Alderhaven inside the app's own process, with no screen, and
// prints the same percentiles as the benchmark on a Mac. Start it with
// `adb shell am instrument`, as android/README.md shows. The session runs
// on this thread, which stands in for the main one.
class BenchmarkRunner : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val code = try {
            val town = context.assets.open("Alderhaven.json").use { it.readBytes() }
            val root = File(targetContext.cacheDir, "benchmark")
            root.deleteRecursively()
            try {
                runBlocking { Benchmark(Phone, root, ::PhoneLayer, ::print).run(town) }
            } finally {
                root.deleteRecursively()
            }
            Activity.RESULT_OK
        } catch (failure: BenchmarkError) {
            print("Failed: ${failure.message}")
            Activity.RESULT_CANCELED
        }
        finish(code, Bundle())
    }

    // To the adb command that started the benchmark, and to the log.
    private fun print(line: String) {
        Log.i("RoadwrightBenchmark", line)
        sendStatus(0, Bundle().apply { putString(REPORT_KEY_STREAMRESULT, line + "\n") })
    }
}

private object Phone : Machine {
    override fun cpuNanos() = Debug.threadCpuTimeNanos()

    // Android marks these old, and they still count. Nothing newer counts
    // the bytes one thread allocates.
    @Suppress("DEPRECATION")
    override fun allocatedBytes() = Debug.getThreadAllocSize().toLong()

    @Suppress("DEPRECATION")
    override fun countAllocations(on: Boolean) {
        if (on) {
            Debug.resetThreadAllocSize()
            Debug.startAllocCounting()
        } else {
            Debug.stopAllocCounting()
        }
    }

    override fun peakMiB(): Double {
        val line = File("/proc/self/status").readLines().first { it.startsWith("VmHWM:") }
        return line.split(Regex("\\s+"))[1].toDouble() / 1024
    }

    // Newer Android hides the load from apps.
    override fun load() = try {
        File("/proc/loadavg").readText().substringBefore(' ').toDouble()
    } catch (_: Exception) {
        Double.NaN
    }

    override fun collections() =
        Debug.getRuntimeStat("art.gc.gc-count").toLong() to Debug.getRuntimeStat("art.gc.gc-time").toLong()
}

// The app's own vehicle drawing, into a phone-sized bitmap at 3×, as the
// iOS benchmark does. Like TrafficView, it unboxes the lists once per step.
// It leaves out the map, the lamps and the screen itself.
private class PhoneLayer : Layer {
    override val width = 390f
    override val height = 844f
    private val bitmap = createBitmap(390 * 3, 844 * 3)
    private val canvas = Canvas(bitmap)
    private val vehicles = VehicleLayer()
    private var status: Status? = null
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lamps = FloatArray(0)

    override fun draw(status: Status, camera: Camera, blend: Float) {
        if (this.status !== status) {
            this.status = status
            positions = status.positions.toFloatArray()
            motion = status.motion.toFloatArray()
            lamps = status.lamps.toFloatArray()
        }
        canvas.drawColor(Color.TRANSPARENT, PorterDuff.Mode.CLEAR)
        canvas.withScale(3f, 3f) {
            look(camera, this@PhoneLayer.width, this@PhoneLayer.height)
            vehicles.draw(this, positions, motion, camera.zoom, blend)
        }
    }

    override fun check() {
        val pixels = IntArray(bitmap.width * bitmap.height)
        bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
        if (pixels.all { it == 0 }) throw BenchmarkError("Empty traffic layer")
    }
}
