package com.playroadwright.benchmark

import com.playroadwright.game.Bounds
import com.playroadwright.game.Camera
import com.playroadwright.game.MapImageRegion
import java.util.Locale
import kotlin.math.abs
import kotlin.math.pow

// The plain part of the map benchmark, which runs in the app on a phone:
// frame times, the camera paths and what a frame of the map showed. It has
// no Android in it, so checkMapMeasurements can try it with fixed inputs.

// One frame as Android timed it. `deadlineMs` is how long the frame had,
// which Android tells from version 12. Before that, a 60 Hz frame.
// `parts` says where the time went.
class FrameTime(val totalMs: Double, val deadlineMs: Double?, val parts: FrameParts? = null) {
    val dropped: Boolean get() = totalMs > (deadlineMs ?: (1000.0 / 60))
}

// Where one frame's time went, as Android splits it. `mainMs` is the main
// thread: input, animation, layout and drawing into a list. Then the
// render thread syncs that list, issues the commands to the graphics card
// and swaps the buffers. `gpuMs` is the graphics card's own time, which
// Android tells from version 12.
class FrameParts(val mainMs: Double, val syncMs: Double, val commandMs: Double, val swapMs: Double, val gpuMs: Double?) {
    companion object {
        // The names of the parts, as the report and the JSON give them.
        val NAMES = listOf("main", "sync", "commands", "swap", "GPU")
    }

    val values: List<Double?> get() = listOf(mainMs, syncMs, commandMs, swapMs, gpuMs)
}

// The frames of one trial: their percentiles and how many missed their deadline.
fun List<FrameTime>.report(label: String, print: (String) -> Unit) {
    if (isEmpty()) {
        print("  $label: no frame drawn")
        return
    }
    val samples = Samples().apply { values += map { it.totalMs } }
    val times = listOf(50, 95, 99, 100).joinToString("/") { "%.2f".format(Locale.ROOT, samples.percentile(it)) }
    print("  $label ms, p50/p95/p99/max $times, dropped ${count { it.dropped }}/$size")
    partsLine(this)?.let { print("  $it") }
}

// One line of p50/p95/max for each part of the frames that has values,
// or null when Android gave no parts.
fun partsLine(frames: List<FrameTime>): String? {
    val parts = frames.mapNotNull { it.parts }
    if (parts.isEmpty()) return null
    val columns = FrameParts.NAMES.indices.mapNotNull { index ->
        val samples = Samples().apply { values += parts.mapNotNull { it.values[index] } }
        if (samples.values.isEmpty()) return@mapNotNull null
        val times = listOf(50, 95, 100).joinToString("/") { "%.2f".format(Locale.ROOT, samples.percentile(it)) }
        "${FrameParts.NAMES[index]} $times"
    }
    return "Parts ms, p50/p95/max: " + columns.joinToString(", ")
}

// One frame on the main thread, in the nanoseconds of System.nanoTime:
// its layout and drawing, from `traversalStart` to `drawEnd`, and when
// the whole frame was done.
class FrameSpan(val traversalStart: Long, val drawEnd: Long, val done: Long)

// When the frame that was laid out or drawn at `moment` was done. Null
// when no frame was, such as when Android lost that frame's report.
fun doneAt(spans: List<FrameSpan>, moment: Long): Long? =
    spans.firstOrNull { moment in it.traversalStart..it.drawEnd }?.done

// Where the play camera looks in each trial, in the points and zoom of
// the app's camera. Each is a fixed path, one step per frame, so a slow
// phone has to show the same views as a fast one.
object MapCameras {
    // The busy road the iOS benchmark looks at, at 4×.
    val CLOSE = Camera(-765.0, -1700.0, 4.0)

    // From fully out to fully in, around the busy road.
    val LEVELS = listOf(0.03, 0.06, 0.12, 0.25, 0.5, 0.65, 1.0, 2.0, 4.0)

    // A zoom where the map shows a picture, not fresh drawing.
    const val MIDDLE = 0.3

    // The whole town fitted to the short side of the screen, as on iOS.
    // `x`, `y`, `side` and `rings` are the middle tile, the size of a tile
    // and the rings of tiles around it, from the map's tile list.
    fun full(x: Double, y: Double, side: Double, rings: Double, width: Double, height: Double) =
        Camera(x, y, maxOf(0.03, minOf(width, height) / (side * (2 * rings + 1))))

    // The iOS zoom sweep: from the whole town to the busy road and back,
    // 30 frames each way, so 240 frames make four round trips.
    fun zoom(index: Int, full: Camera): Camera {
        val progress = 1 - abs((index % 60) / 30.0 - 1)
        val zoom = full.zoom * (CLOSE.zoom / full.zoom).pow(progress)
        val pan = (1 - full.zoom / zoom) / (1 - full.zoom / CLOSE.zoom)
        return Camera(full.x + (CLOSE.x - full.x) * pan, full.y + (CLOSE.y - full.y) * pan, zoom)
    }

    // A steady pan to the east through `middle`, `points` on screen each
    // frame, over `frames` frames.
    fun pan(index: Int, frames: Int, middle: Camera, points: Double): Camera {
        val step = points / middle.zoom
        return middle.copy(x = middle.x + (index - frames / 2.0) * step)
    }

    // A short pinch from one zoom to another around the same place, even
    // on the zoom's own scale.
    fun pinch(from: Camera, to: Camera, step: Int, steps: Int): Camera {
        // End on `to` itself, so the last step matches it exactly.
        if (step >= steps) return to
        val progress = step.toDouble() / steps
        return to.copy(zoom = from.zoom * (to.zoom / from.zoom).pow(progress))
    }
}

// What a frame of the map showed. BLANK: nothing yet. STALE: an older map
// than the town's. COARSE: a picture with fewer pixels than the screen
// needs. SHARP: a picture as sharp as needed. FRESH: drawn fresh.
enum class MapLook {
    BLANK,
    STALE,
    COARSE,
    SHARP,
    FRESH;

    val sharp: Boolean get() = this == SHARP || this == FRESH
}

// What the map view shows, read the way it picks its picture. `drawn`
// says it has a map at all, `current` that the map is the town's latest.
// `town` is the picture of the whole town, `picture` the one on screen,
// null while it draws fresh. The camera and size are those of the view.
fun mapLook(
    drawn: Boolean,
    current: Boolean,
    town: MapImageRegion?,
    picture: MapImageRegion?,
    camera: Camera,
    width: Double,
    height: Double,
    density: Double,
): MapLook {
    if (!drawn) return MapLook.BLANK
    if (!current) return MapLook.STALE
    if (picture == null) return MapLook.FRESH
    val wide = width / camera.zoom
    val high = height / camera.zoom
    val visible = town?.let { Bounds.of(camera.x - wide / 2, camera.y - high / 2, wide, high).intersection(it.world) }
        ?: return MapLook.SHARP
    return if (picture.covers(visible, camera.zoom * density)) MapLook.SHARP else MapLook.COARSE
}

// Whether a measure grew at every sample, as memory that is never given
// back does. Three samples at least, so one step up is not a trend.
fun alwaysGrew(values: List<Double>) = values.size >= 3 && values.zipWithNext().all { (a, b) -> b > a }

// Run before the map benchmark. These checks use fixed inputs, never machine speed.
fun checkMapMeasurements() {
    check(FrameTime(17.0, null).dropped && !FrameTime(16.0, null).dropped)
    check(FrameTime(9.0, 8.33).dropped && !FrameTime(20.0, 33.3).dropped)
    // A draw belongs to the frame whose layout and drawing hold it, not to
    // a later frame that was meant to start before it.
    val spans = listOf(FrameSpan(100, 110, 140), FrameSpan(108 + 8, 130, 150))
    check(doneAt(spans, 105) == 140L && doneAt(spans, 110) == 140L && doneAt(spans, 120) == 150L)
    check(doneAt(spans, 112) == null && doneAt(emptyList(), 105) == null)
    check(partsLine(listOf(FrameTime(1.0, null))) == null)
    val parted = (1..20).map { FrameTime(10.0, null, FrameParts(it.toDouble(), 1.0, 2.0, 3.0, if (it == 1) 4.0 else null)) }
    check(
        partsLine(parted) ==
            "Parts ms, p50/p95/max: main 10.00/19.00/20.00, sync 1.00/1.00/1.00, commands 2.00/2.00/2.00, " +
            "swap 3.00/3.00/3.00, GPU 4.00/4.00/4.00",
    )
    check(partsLine(listOf(FrameTime(1.0, null, FrameParts(1.0, 1.0, 1.0, 1.0, null))))?.contains("GPU") == false)

    val full = MapCameras.full(10.0, 20.0, 1040.0, 2.0, 390.0, 844.0)
    check(full == Camera(10.0, 20.0, 0.075))
    check(MapCameras.full(0.0, 0.0, 1040.0, 50.0, 390.0, 844.0).zoom == 0.03)
    // The sweep starts at the whole town, reaches the busy road halfway
    // and comes back, as on iOS.
    check(MapCameras.zoom(0, full) == full)
    val close = MapCameras.zoom(30, full)
    check(abs(close.zoom - 4) < 1e-9 && abs(close.x - MapCameras.CLOSE.x) < 1e-9 && abs(close.y - MapCameras.CLOSE.y) < 1e-9)
    check(MapCameras.zoom(15, full) == MapCameras.zoom(45, full))
    check(MapCameras.zoom(60, full) == full)
    val pan = Camera(100.0, 50.0, 0.5)
    check(MapCameras.pan(120, 240, pan, 4.0) == pan)
    check(MapCameras.pan(121, 240, pan, 4.0) == Camera(108.0, 50.0, 0.5))
    val pinch = MapCameras.pinch(Camera(0.0, 0.0, 1.0), Camera(5.0, 6.0, 4.0), 1, 2)
    check(pinch == Camera(5.0, 6.0, 2.0))
    val target = Camera(-765.0, -1700.0, 0.65)
    check(MapCameras.pinch(Camera(0.0, 0.0, 0.5), target, 12, 12) === target)

    // A town of 1,000 metres in a 500-pixel picture: half a pixel a metre.
    val town = MapImageRegion(Bounds(0.0, 0.0, 1000.0, 1000.0), 500, 500)
    val corner = MapImageRegion(Bounds(0.0, 0.0, 200.0, 200.0), 600, 600)
    fun look(picture: MapImageRegion?, zoom: Double, drawn: Boolean = true, current: Boolean = true) =
        mapLook(drawn, current, town, picture, Camera(100.0, 100.0, zoom), 100.0, 100.0, 2.0)
    check(look(town, 0.1, drawn = false) == MapLook.BLANK)
    check(look(town, 0.1, current = false) == MapLook.STALE)
    check(look(null, 4.0) == MapLook.FRESH)
    // At 0.1× on a 2× screen the view needs 0.2 pixels a metre.
    check(look(town, 0.1) == MapLook.SHARP)
    check(look(town, 1.0) == MapLook.COARSE)
    // 100 points at 1× is 100 metres, which needs 2 pixels a metre.
    check(look(corner, 1.0) == MapLook.SHARP)
    check(look(corner, 2.0) == MapLook.COARSE)
    // A view beyond the town shows only grass.
    check(mapLook(true, true, town, town, Camera(5000.0, 5000.0, 4.0), 100.0, 100.0, 2.0) == MapLook.SHARP)
    check(MapLook.FRESH.sharp && !MapLook.COARSE.sharp)

    check(alwaysGrew(listOf(1.0, 2.0, 3.0)) && !alwaysGrew(listOf(1.0, 2.0)) && !alwaysGrew(listOf(1.0, 3.0, 3.0)))
}
