package com.playroadwright

import android.app.Activity
import android.app.ActivityManager
import android.app.Instrumentation
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Debug
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.view.FrameMetrics
import android.view.MotionEvent
import android.view.ViewTreeObserver
import android.view.Window
import android.view.WindowManager
import androidx.core.view.allViews
import com.playroadwright.benchmark.BenchmarkError
import com.playroadwright.benchmark.FrameParts
import com.playroadwright.benchmark.FrameSpan
import com.playroadwright.benchmark.FrameTime
import com.playroadwright.benchmark.MapCameras
import com.playroadwright.benchmark.MapLook
import com.playroadwright.benchmark.Samples
import com.playroadwright.benchmark.alwaysGrew
import com.playroadwright.benchmark.checkMapMeasurements
import com.playroadwright.benchmark.doneAt
import com.playroadwright.benchmark.mapLook
import com.playroadwright.benchmark.prepareEvening
import com.playroadwright.benchmark.report
import com.playroadwright.feedback.GameSound
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.areas.planAreas
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.land.tileRadius
import com.playroadwright.game.layouts.LayoutTool
import com.playroadwright.game.layouts.chooseLayout
import com.playroadwright.game.layouts.interchange
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.roads.StreetTool
import com.playroadwright.game.roads.advanced.RoadEditMode
import com.playroadwright.game.roads.advanced.RoadEditTool
import com.playroadwright.game.roads.advanced.editRoads
import com.playroadwright.game.roads.chooseRoadHeight
import com.playroadwright.game.roads.clipboard.ClipboardTool
import com.playroadwright.game.roads.clipboard.openClipboard
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.map.OverviewShowing
import com.playroadwright.map.OverviewView
import java.io.File
import java.util.Locale
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.android.awaitFrame
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

// Measures the map of Alderhaven in the real app on screen: frame times,
// how long a zoom takes to turn sharp, and memory. It ports the zoom
// benchmark of ios/Benchmark/Zoom.md: the benchmark sets the play camera
// once per frame along a fixed path. Start it with `adb shell am
// instrument`, as android/README.md shows. `-e minutes N` sets how long
// the town plays at the end to watch memory, 3 when left out. `-e only
// edits,planner` runs only these parts of: frames, settle, edits, previews,
// planner and memory.
class MapBenchmarkRunner : Instrumentation() {
    // Three samples at least, so the soak can tell memory that keeps growing.
    private var minutes = 3
    // The parts to run, such as "edits,planner". All of them when left out.
    private var only = emptySet<String>()

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        minutes = arguments?.getString("minutes")?.toIntOrNull()?.coerceAtLeast(0) ?: minutes
        only = arguments?.getString("only")?.split(',')?.toSet() ?: only
        start()
    }

    override fun onStart() {
        val code = try {
            // First of all, so a file left by an earlier run can never
            // pass for this one's, even when the run fails at once.
            File(targetContext.getExternalFilesDir(null), MapBenchmark.FILE).delete()
            checkMapMeasurements()
            MapBenchmark(this, minutes, only, ::print).run()
            Activity.RESULT_OK
        } catch (failure: Throwable) {
            // A failed check, a town Rust refused or a bug: say so, rather
            // than crash with nothing on the command line.
            print("Failed: $failure")
            Activity.RESULT_CANCELED
        }
        finish(code, Bundle())
    }

    // To the adb command that started the benchmark, and to the log.
    private fun print(line: String) {
        Log.i("RoadwrightMapBenchmark", line)
        sendStatus(0, Bundle().apply { putString(REPORT_KEY_STREAMRESULT, line + "\n") })
    }
}

private class MapBenchmark(
    private val instrumentation: Instrumentation,
    private val minutes: Int,
    private val only: Set<String>,
    private val print: (String) -> Unit,
) {
    private val context = instrumentation.targetContext
    private val json = JSONObject()
    private val started = System.nanoTime()
    private lateinit var activity: MainActivity
    private lateinit var overview: OverviewView
    private lateinit var map: MapView
    private lateinit var frames: FrameRecorder
    private val session: Session get() = activity.model.session
    // The benchmark's own data waits on disk, so it stays out of the
    // memory it measures: the evening town, as the other benchmark plays
    // it, and the frame times of each trial, one line each, until the run
    // writes its JSON after the last sample.
    private val evening = File(context.cacheDir, "map-benchmark-evening.json")
    private val trials = File(context.cacheDir, "map-benchmark-trials.jsonl")

    fun run() = runBlocking {
        check(context.packageName.endsWith(".benchmark")) { "Run only in the benchmark build" }
        evening.writeBytes(prepareEvening(context.assets.open("Alderhaven.json").use { it.readBytes() }))
        trials.delete()
        // This build has a data folder of its own. Start with no towns, so
        // each run opens the same ones.
        File(context.filesDir, "towns").deleteRecursively()
        val file = File(context.getExternalFilesDir(null), FILE)
        try {
            device()
            val launch = Intent(Intent.ACTION_MAIN).setClassName(context, MainActivity::class.java.name)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                // No sound, on a phone or an emulator. See GameSound.
                .putExtra("ROADWRIGHT_AUDIO", "0")
            activity = instrumentation.startActivitySync(launch) as MainActivity
            try {
                withContext(Dispatchers.Main.immediate) { measure() }
            } finally {
                withContext(Dispatchers.Main.immediate) {
                    session.playing = false
                    activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    activity.finish()
                }
            }
            json.put("failed", JSONObject.NULL)
        } catch (failure: Throwable) {
            // Keep what was measured before the failure, and say why it stopped.
            json.put("failed", failure.toString())
            throw failure
        } finally {
            // A line cut short by the failure must not hide why the run stopped.
            val kept = if (trials.exists()) trials.readLines().mapNotNull { runCatching { JSONObject(it) }.getOrNull() } else emptyList()
            json.put("trials", JSONArray(kept))
            file.writeText(json.toString(1))
            print("Wrote the samples to ${file.path}")
            evening.delete()
            trials.delete()
        }
    }

    private fun device() {
        val metrics = context.resources.displayMetrics
        val manager = context.getSystemService(ActivityManager::class.java)
        val maxMiB = Runtime.getRuntime().maxMemory() / 1_048_576
        val line = "${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), " +
            "${metrics.widthPixels} × ${metrics.heightPixels} px at ${metrics.densityDpi} dpi " +
            "(%.2f×), heap limit ${manager.memoryClass} MiB, ${manager.largeMemoryClass} MiB large, ".format(Locale.ROOT, metrics.density) +
            "$maxMiB MiB in this process"
        print(line)
        json.put(
            "device",
            JSONObject().put("manufacturer", Build.MANUFACTURER).put("model", Build.MODEL)
                .put("android", Build.VERSION.RELEASE).put("api", Build.VERSION.SDK_INT)
                .put("widthPixels", metrics.widthPixels).put("heightPixels", metrics.heightPixels)
                .put("densityDpi", metrics.densityDpi).put("density", metrics.density.toDouble())
                .put("memoryClassMiB", manager.memoryClass).put("largeMemoryClassMiB", manager.largeMemoryClass)
                .put("maxMemoryMiB", maxMiB),
        )
    }

    private suspend fun measure() {
        // The app decides once whether it may play sound. The launch said no.
        if (GameSound.enabled(activity.intent)) throw BenchmarkError("The app may play sound")
        // A screen that goes off stops the app and pauses the town. Keep it
        // on for this run only. The game itself never sets this.
        activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        // No touch feedback either. This build keeps its own settings.
        val feedback = activity.model.feedback
        feedback.mix = feedback.mix.copy(muted = true, haptics = false)
        map = activity.window.decorView.allViews.filterIsInstance<MapView>().single()
        overview = activity.window.decorView.allViews.filterIsInstance<OverviewView>().singleOrNull()
            ?: throw BenchmarkError("No map on screen")
        @Suppress("DEPRECATION")
        val hertz = activity.windowManager.defaultDisplay.refreshRate
        print("Map ${overview.width} × ${overview.height} px, %.0f Hz".format(Locale.ROOT, hertz))
        json.getJSONObject("device").put("mapWidthPixels", overview.width).put("mapHeightPixels", overview.height)
            .put("hertz", hertz.toDouble())
        frames = FrameRecorder(activity.window)
        try {
            open()
            memory("Opened")
            part("frames") {
                trials()
                memory("After the frame trials")
            }
            part("settle") { settling() }
            part("edits") { edits() }
            part("previews") { previews() }
            part("planner") { planner() }
            part("memory") {
                zoomAround()
                memory("After zooming in and out three times")
                trim()
                soak()
            }
        } finally {
            frames.close()
        }
    }

    private suspend fun part(name: String, run: suspend () -> Unit) {
        if (only.isEmpty() || name in only) run()
    }

    // Open a fresh copy of the evening town and wait until its map is painted.
    private suspend fun open() {
        // The app opens the starter town first.
        waitFor("the app to open a town", 60_000) { !session.loading && session.status != null }
        session.load(Source.Import(evening.readBytes()))
        waitFor("Alderhaven to open", 60_000) { !session.loading }
        session.error?.let { throw BenchmarkError(it) }
        if (session.status?.level != 100u) throw BenchmarkError("Alderhaven did not open")
        waitForMap()
    }

    private suspend fun waitForMap() =
        waitFor("the map to settle", 60_000) { !session.loading && overview.settled(session.map) }

    // The whole town fitted to the map, as on iOS.
    private fun full(): Camera {
        val paths = session.map!!
        val tiles = paths.snapshot.tiles
        val density = overview.resources.displayMetrics.density.toDouble()
        return MapCameras.full(
            tiles[1].toDouble(), tiles[2].toDouble(), tiles[3].toDouble(), paths.tileRadius.toDouble(),
            overview.width / density, overview.height / density)
    }

    // One view of the frame trials: its name, whether its camera moves, and
    // its camera at each frame, given the whole-town camera.
    private class View(val name: String, val moves: Boolean, val path: (Int, Camera) -> Camera)

    // Each view paused, at Normal and at Fastest, from a fresh copy of the
    // town, as iOS does.
    private suspend fun trials() {
        val middle = MapCameras.CLOSE.copy(zoom = MapCameras.MIDDLE)
        val views = listOf(
            View("full", false) { _, full -> full },
            View("close", false) { _, _ -> MapCameras.CLOSE },
            View("zoom", true) { index, full -> MapCameras.zoom(index, full) },
            View("pan at ${MapCameras.MIDDLE}", true) { index, _ -> MapCameras.pan(index, TRIAL_FRAMES, middle, PAN_POINTS) },
            View("pan at ${MapCameras.CLOSE.zoom}", true) { index, _ ->
                MapCameras.pan(index, TRIAL_FRAMES, MapCameras.CLOSE, PAN_POINTS)
            },
        )
        for ((index, view) in views.withIndex()) {
            if (index > 0) open()
            val full = full()
            for (speed in listOf(null, Playback.Speed.NORMAL, Playback.Speed.FASTEST)) {
                trial(view, speed) { view.path(it, full) }
            }
        }
    }

    private suspend fun trial(view: View, speed: Playback.Speed?, path: (Int) -> Camera) {
        session.camera = path(0)
        repeat(30) { awaitFrame() }
        if (speed != null) session.play(speed)
        val before = session.status!!
        val garbage = Phone.garbage()
        frames.record()
        val start = awaitFrame()
        for (index in 1..TRIAL_FRAMES) {
            session.camera = path(index)
            awaitFrame()
        }
        val end = awaitFrame()
        val after = session.status!!
        val collected = Phone.garbage() - garbage
        session.playing = false
        session.waitForInput()
        // `start` and `end` are frame times as Choreographer gives them.
        val within = frames.stop().filter { it.vsync > start && it.vsync < end }
        val drawn = within.map { it.time }
        val lost = within.sumOf { it.lost }
        val playing = speed?.title ?: "paused"
        print(
            "${view.name}, $playing, $TRIAL_FRAMES frames asked, ${drawn.size} drawn, " +
                "tick ${before.tick} → ${after.tick}, ${before.vehicles} → ${after.vehicles} vehicles, " +
                "${collected.collections} collections, ${collected.ms} ms collecting",
        )
        drawn.report("Frame", print)
        // Android drops the times of frames when this listener falls behind.
        if (lost > 0) print("  $lost frame times lost, missing from the line above")
        trials.appendText(
            JSONObject().put("view", view.name).put("speed", playing)
                .put("tick", before.tick.toLong()).put("endTick", after.tick.toLong())
                .put("vehicles", before.vehicles.toLong()).put("endVehicles", after.vehicles.toLong())
                .put("collections", collected.collections).put("collectionMs", collected.ms)
                .put("lostFrameTimes", lost)
                .put("totalMs", JSONArray(drawn.map { it.totalMs }))
                .put("deadlineMs", JSONArray(drawn.map { it.deadlineMs ?: JSONObject.NULL }))
                .put(
                    "parts",
                    JSONObject().apply {
                        for ((index, name) in FrameParts.NAMES.withIndex()) {
                            put("${name}Ms", JSONArray(drawn.map { it.parts?.value(index) ?: JSONObject.NULL }))
                        }
                    },
                ).toString() + "\n",
        )
        // A moving camera or a playing town must draw.
        if (drawn.isEmpty() && (speed != null || view.moves)) {
            throw BenchmarkError("No frame times for ${view.name}, $playing")
        }
        // Session.play does nothing while a tool is open or a town loads.
        if (speed != null && after.tick == before.tick) {
            throw BenchmarkError("The town did not play during ${view.name}, $playing")
        }
    }

    // One zoom level of the settle: the camera it ends on, when it last
    // moved, the first sharp frame drawn with that camera, and how the
    // frames drawn with that camera before it looked.
    private class Level(val zoom: Double, val camera: Camera, val changed: Long) {
        var sharp: Long? = null
        val before = mutableListOf<MapLook>()
    }

    // Pinch to each zoom over the busy road, paused and at Normal, and time
    // how long the map takes to show it at full sharpness.
    private suspend fun settling() {
        val results = JSONArray().also { json.put("settle", it) }
        // The level being measured. Each frame drawn adds to it until one
        // shows its camera sharp.
        var level: Level? = null
        val listener = ViewTreeObserver.OnDrawListener {
            val measured = level
            if (measured == null || measured.sharp != null) return@OnDrawListener
            val showing = overview.showing()
            val look = look(showing)
            // The camera reaches the map a frame or two later. Count only
            // the frames that show the new camera.
            if (showing.camera != measured.camera) return@OnDrawListener
            if (look.sharp) measured.sharp = System.nanoTime() else measured.before += look
        }
        overview.viewTreeObserver.addOnDrawListener(listener)
        try {
            for (speed in listOf(null, Playback.Speed.NORMAL)) {
                val playing = speed?.title ?: "paused"
                print("Zoom settle, $playing, around the busy road")
                // Start from the last level, so the first pinch moves too.
                session.camera = MapCameras.CLOSE.copy(zoom = MapCameras.LEVELS.last())
                waitForMap()
                if (speed != null) session.play(speed)
                val firstTick = session.status!!.tick
                val levels = mutableListOf<Level>()
                frames.record()
                for (zoom in MapCameras.LEVELS) {
                    val from = session.camera!!
                    val to = MapCameras.CLOSE.copy(zoom = zoom)
                    for (step in 1..PINCH_FRAMES) {
                        awaitFrame()
                        session.camera = MapCameras.pinch(from, to, step, PINCH_FRAMES)
                    }
                    val measured = Level(zoom, to, System.nanoTime())
                    level = measured
                    levels += measured
                    while (measured.sharp == null && System.nanoTime() - measured.changed < SETTLE_LIMIT_NANOS) {
                        awaitFrame()
                    }
                    level = null
                }
                if (speed != null && session.status!!.tick == firstTick) {
                    throw BenchmarkError("The town did not play during the zoom settle")
                }
                session.playing = false
                session.waitForInput()
                // End each time when its sharp frame was done, as Android
                // timed it. One wait for all the levels, after the last.
                val spans = frames.stop().map { it.span }
                for (measured in levels) report(measured, spans, playing, results)
            }
        } finally {
            overview.viewTreeObserver.removeOnDrawListener(listener)
        }
    }

    private fun report(level: Level, spans: List<FrameSpan>, playing: String, results: JSONArray) {
        val sharp = level.sharp
        val done = sharp?.let { doneAt(spans, it) }
        val ms = sharp?.let { ((done ?: it) - level.changed) / 1e6 }
        val counts = level.before.groupingBy { it }.eachCount()
        fun count(look: MapLook) = counts[look] ?: 0
        print(
            "  Zoom ${level.zoom}: " + (ms?.let { "sharp after %.1f ms".format(Locale.ROOT, it) } ?: "not sharp after 5 s") +
                ", frames before it: ${level.before.size} " +
                "(${count(MapLook.BLANK)} blank, ${count(MapLook.COARSE)} coarse, ${count(MapLook.STALE)} stale)",
        )
        if (sharp != null && done == null) print("  No frame time for the sharp frame: the time ends at its drawing")
        results.put(
            JSONObject().put("speed", playing).put("zoom", level.zoom).put("settleMs", ms ?: JSONObject.NULL)
                .put("frameTimed", done != null).put("framesBefore", level.before.size)
                .put("blank", count(MapLook.BLANK)).put("coarse", count(MapLook.COARSE)).put("stale", count(MapLook.STALE)),
        )
    }

    private fun look(showing: OverviewShowing) = mapLook(showing.paths != null, showing.paths === session.map, showing.sharp)

    // Build a street on open land, take it back and build it again, and
    // time how long the map takes to show each change at full sharpness.
    private suspend fun edits() {
        val results = JSONArray().also { json.put("edits", it) }
        print("Map redraw after an edit, paused")
        for (zoom in listOf(MapCameras.CLOSE.zoom, 1.0, MapCameras.MIDDLE)) {
            open()
            session.camera = MapCameras.LAND.copy(zoom = zoom)
            waitForMap()
            val times = mutableListOf<Double>()
            val roads = mutableListOf<Double>()
            suspend fun time(adds: Boolean, edit: () -> Unit) {
                val before = session.map
                val start = System.nanoTime()
                edit()
                // A new road shows before the pictures have it.
                if (adds) {
                    waitFor("the new road", 20_000) {
                        session.map !== before && (map.showsNewRoads || look(overview.showing()) != MapLook.STALE)
                    }
                    roads += (System.nanoTime() - start) / 1e6
                }
                waitFor("the edit to show", 20_000) { session.map !== before && look(overview.showing()).sharp }
                times += (System.nanoTime() - start) / 1e6
                waitForMap()
            }
            session.street()
            for (x in listOf(-40.0, 40.0)) {
                val stroke = Stroke(Point(MapCameras.LAND.x + x, MapCameras.LAND.y), zoom)
                if (x < 0) session.touch(stroke, ended = true) else time(adds = true) { session.touch(stroke, ended = true) }
                session.waitForInput()
            }
            session.stopDrawing()
            frames.record()
            repeat(3) {
                time(adds = false) { session.undo() }
                time(adds = true) { session.redo() }
            }
            val drawn = frames.stop().map { it.time }
            print("  Zoom $zoom: " + times.joinToString { "%.0f".format(Locale.ROOT, it) } + " ms")
            print("  New road shows: " + roads.joinToString { "%.0f".format(Locale.ROOT, it) } + " ms, ${drawn.size} frames drawn meanwhile")
            drawn.report("Frame", print)
            results.put(
                JSONObject().put("zoom", zoom).put("ms", JSONArray(times)).put("roadMs", JSONArray(roads))
                    .put("frameMs", JSONArray(drawn.map { it.totalMs })))
        }
    }

    // Drag each road tool over open land, one move of the finger for each
    // frame, with the magnifier open. A step is the time from the move to
    // its preview. The frames show what drawing it costs.
    private suspend fun previews() {
        val results = JSONArray().also { json.put("previews", it) }
        print("One step of a preview, paused")
        val density = map.resources.displayMetrics.density
        val roads = StreetTool.roads
        suspend fun drag(label: String, zoom: Double, preview: () -> Any?, allowed: () -> Boolean, rest: Long = 0, prepare: suspend () -> Unit) {
            session.stopDrawing()
            session.camera = MapCameras.LAND.copy(zoom = zoom)
            prepare()
            session.waitForQueue()
            waitForMap()
            repeat(10) { awaitFrame() }
            val down = SystemClock.uptimeMillis()
            fun touch(action: Int, step: Int) {
                // Across the middle of the map, clear of the bars.
                val x = map.width / 2f - 110 * density + step * density * 1.6f
                val y = map.height / 2f + 60 * density - step * density
                val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
                map.dispatchTouchEvent(event)
                event.recycle()
            }
            touch(MotionEvent.ACTION_DOWN, 0)
            delay(rest)
            session.waitForQueue()
            val steps = Samples()
            var shown = 0
            var open = 0
            frames.record()
            for (step in 1..PREVIEW_STEPS) {
                awaitFrame()
                val before = preview()
                val start = System.nanoTime()
                touch(MotionEvent.ACTION_MOVE, step)
                session.waitForQueue()
                if (preview() == null || preview() === before) continue
                steps.values += (System.nanoTime() - start) / 1e6
                shown += 1
                if (allowed()) open += 1
            }
            val drawn = frames.stop().map { it.time }
            touch(MotionEvent.ACTION_CANCEL, PREVIEW_STEPS)
            session.waitForQueue()
            if (shown == 0) throw BenchmarkError("No preview for $label")
            print("$label at $zoom, $shown previews, $open allowed")
            steps.report("Step", 1000.0 / 60, print)
            drawn.report("Frame", print)
            results.put(
                JSONObject().put("tool", label).put("zoom", zoom).put("allowed", open).put("stepMs", JSONArray(steps.values))
                    .put("frameMs", JSONArray(drawn.map { it.totalMs })).put("mainMs", JSONArray(drawn.map { it.parts?.value(0) ?: 0 })))
        }
        open()
        val street = { session.tool as StreetTool }
        for ((label, choice, paired) in listOf(
            Triple("Street", roads[0], false),
            Triple("Street to level 2", roads.first { it.backward > 0u && it.forward > 1u }, false),
            Triple("Divided highway", roads.first { it.divided }, true),
        )) {
            drag(label, 2.0, { street().preview }, { street().preview?.allowed == true }) {
                session.street(choice, paired)
                if (label.endsWith("2")) session.chooseRoadHeight(2)
                // Both ways of a highway start from a pin.
                if (paired) session.touch(Stroke(Point(MapCameras.LAND.x - 40, MapCameras.LAND.y + 60), 2.0), ended = true)
            }
        }
        val edit = { session.tool as RoadEditTool }
        drag("Grid", 0.5, { edit().plan }, { edit().plan?.allowed == true }) {
            session.editRoads(RoadEditMode.GRID)
            for (x in listOf(-200.0, 200.0)) {
                session.touch(Stroke(Point(MapCameras.LAND.x + x, MapCameras.LAND.y - 200), 0.5), ended = true)
            }
        }
        val layout = { session.tool as LayoutTool }
        for (choice in listOf(LayoutTool.choices.first { !it.interchange }, LayoutTool.choices.last { it.interchange })) {
            drag(choice.name, 0.5, { layout().preview }, { layout().preview?.allowed == true }) { session.chooseLayout(choice) }
        }
        val clipboard = { session.tool as ClipboardTool }
        drag("Paste", 0.5, { clipboard().preview }, { clipboard().preview?.allowed == true }) {
            session.openClipboard()
            val from = Stroke(Point(-2000.0, -900.0), 0.5)
            session.touch(from.moved(Point(-1600.0, -400.0)), ended = true)
            session.waitForQueue()
            clipboard().let { it.takeArea(cut = false, id = it.preview!!.id) }
        }
        // A finger that rests first aims one building.
        val building = { session.tool as BuildingTool }
        val factory = session.deck.choices.first { it.name == "Copper factory" }
        drag("Copper factory", 1.0, { building().site }, { building().site?.allowed == true }, rest = 700) {
            session.buildings(BuildingTool.Mode.Place(factory.model))
        }
        session.stopDrawing()
    }

    // Open Towns & districts and pan its map, near and far.
    private suspend fun planner() {
        val results = JSONArray().also { json.put("planner", it) }
        open()
        suspend fun time(label: String, run: suspend () -> Unit) {
            frames.record()
            run()
            val drawn = frames.stop().map { it.time }
            print("Towns & districts, $label, ${drawn.size} frames drawn")
            drawn.report("Frame", print)
            results.put(JSONObject().put("label", label).put("totalMs", JSONArray(drawn.map { it.totalMs })))
        }
        time("opening") {
            session.planAreas()
            waitFor("the planner to open", 20_000) { (session.tool as? AreaPlanner)?.report != null }
            delay(1_500.milliseconds)
        }
        val planner = session.tool as AreaPlanner
        for (zoom in listOf(MapCameras.MIDDLE, 1.0)) {
            val from = MapCameras.CLOSE.copy(zoom = zoom)
            planner.camera = from
            delay(1_500.milliseconds)
            time("pan at $zoom") {
                for (index in 1..TRIAL_FRAMES) {
                    planner.camera = MapCameras.pan(index, TRIAL_FRAMES, from, PAN_POINTS)
                    awaitFrame()
                }
            }
        }
        memory("In Towns & districts")
        collect()
        memory("In Towns & districts, after collecting garbage")
        session.stopDrawing()
        waitForMap()
    }

    // All the way in and out, three times, 30 frames each way.
    private suspend fun zoomAround() {
        repeat(3) {
            for ((from, to) in listOf(MapCameras.OUT to MapCameras.IN, MapCameras.IN to MapCameras.OUT)) {
                for (step in 1..30) {
                    session.camera = MapCameras.pinch(from, to, step, 30)
                    awaitFrame()
                }
            }
        }
        waitForMap()
    }

    // Ask Android for memory back, as it does when the phone runs low. The
    // map must let go of its sharp pictures.
    private suspend fun trim() {
        session.camera = MapCameras.CLOSE.copy(zoom = MapCameras.MIDDLE)
        waitForMap()
        val before = overview.pictureBytes().second
        memory("Before trimming memory")
        val answer = withContext(Dispatchers.IO) { shell("am send-trim-memory ${Process.myPid()} RUNNING_LOW") }
        if (answer.isNotBlank()) print("  am send-trim-memory: ${answer.trim()}")
        waitFor("the sharp pictures to go", 5_000) { overview.pictureBytes().second == 0L }
        if (before == 0L) print("  The map held no sharp picture to let go of")
        memory("After trimming memory")
        collect()
        memory("After trimming memory and collecting garbage")
    }

    // What nothing uses any more goes only once it is collected.
    private suspend fun collect() = withContext(Dispatchers.Default) {
        repeat(2) {
            Runtime.getRuntime().gc()
            delay(500.milliseconds)
        }
    }

    // Play at Normal and sample memory once a minute, so memory that keeps
    // growing shows.
    private suspend fun soak() {
        if (minutes == 0) return
        print("Playing at Normal for $minutes minutes")
        session.camera = full()
        session.play(Playback.Speed.NORMAL)
        val samples = mutableListOf<JSONObject>()
        repeat(minutes) {
            delay(1.minutes)
            if (!session.playing) throw BenchmarkError(session.error ?: "The town stopped playing")
            samples += memory("Minute ${it + 1}, tick ${session.status!!.tick}, ${session.status!!.vehicles} vehicles", "soak")
        }
        session.playing = false
        session.waitForInput()
        if (samples.size < 3) {
            print("  Too few minutes to tell whether memory keeps growing: run 3 at least")
            return
        }
        for (key in listOf("totalPssKiB", "javaUsedKiB", "nativeKiB")) {
            // A short soak can rise every minute by chance, as the garbage
            // collector frees memory in its own time.
            if (alwaysGrew(samples.map { it.getDouble(key) })) {
                print("  $key grew every minute" + if (samples.size < 10) ", which a short run can show by chance" else "")
            }
        }
    }

    // Write down the memory of the process now.
    private suspend fun memory(label: String, group: String = "memory"): JSONObject {
        val (town, sharp) = overview.pictureBytes()
        val sample = withContext(Dispatchers.Default) {
            val runtime = Runtime.getRuntime()
            val info = Debug.MemoryInfo().also(Debug::getMemoryInfo)
            fun stat(name: String) = info.getMemoryStat(name)?.toLongOrNull() ?: -1
            val garbage = Phone.garbage()
            JSONObject().put("label", label).put("seconds", (System.nanoTime() - started) / 1e9)
                .put("javaUsedKiB", (runtime.totalMemory() - runtime.freeMemory()) / 1024)
                .put("nativeKiB", Debug.getNativeHeapAllocatedSize() / 1024)
                .put("totalPssKiB", info.totalPss.toLong())
                .put("javaHeapKiB", stat("summary.java-heap")).put("nativeHeapKiB", stat("summary.native-heap"))
                .put("graphicsKiB", stat("summary.graphics")).put("summaryPssKiB", stat("summary.total-pss"))
                .put("townPictureKiB", town / 1024).put("sharpPicturesKiB", sharp / 1024)
                .put("collections", garbage.collections).put("collectionMs", garbage.ms)
                .put("blockingMs", garbage.blockingMs ?: -1).put("allocatedBytes", garbage.allocated ?: -1)
        }
        fun mib(key: String) = "%.1f".format(Locale.ROOT, sample.getLong(key) / 1024.0)
        print(
            "$label: PSS ${mib("totalPssKiB")} MiB (Java heap ${mib("javaHeapKiB")}, native heap ${mib("nativeHeapKiB")}, " +
                "graphics ${mib("graphicsKiB")}), Java used ${mib("javaUsedKiB")}, native allocated ${mib("nativeKiB")}, " +
                "map pictures ${mib("townPictureKiB")} + ${mib("sharpPicturesKiB")} MiB, " +
                "${sample.getLong("collections")} collections so far",
        )
        json.append(group, sample)
        return sample
    }

    private fun shell(command: String): String {
        val output = instrumentation.uiAutomation.executeShellCommand(command)
        return ParcelFileDescriptor.AutoCloseInputStream(output).use { it.readBytes().decodeToString() }
    }

    // Run frames until `done`, or fail after `limit` milliseconds.
    private suspend fun waitFor(what: String, limit: Long, done: () -> Boolean) {
        val start = System.nanoTime()
        while (!done()) {
            if (System.nanoTime() - start > limit * 1_000_000) throw BenchmarkError("Gave up waiting for $what")
            delay(POLL)
        }
    }

    companion object {
        const val FILE = "map-benchmark.json"
        val POLL = 4.milliseconds
        // As many frames as each iOS phase.
        const val TRIAL_FRAMES = 240
        const val PINCH_FRAMES = 12
        const val PREVIEW_STEPS = 120
        // Points the map moves each frame in a pan.
        const val PAN_POINTS = 4.0
        const val SETTLE_LIMIT_NANOS = 5_000_000_000L
    }
}

// The frames the window draws while asked to, as Android times them.
// Nothing is kept between windows.
private class FrameRecorder(private val window: Window) : Window.OnFrameMetricsAvailableListener {
    // `vsync` is the frame time Choreographer gave this frame's callbacks,
    // which Android moves later when a frame starts late. `lost` counts
    // the reports Android dropped just before this one.
    class Frame(val vsync: Long, val time: FrameTime, val span: FrameSpan, val lost: Int)

    private val thread = HandlerThread("frame times").apply { start() }
    private val frames = mutableListOf<Frame>()
    @Volatile private var recording = false

    init {
        window.addOnFrameMetricsAvailableListener(this, Handler(thread.looper))
    }

    override fun onFrameMetricsAvailable(window: Window, metrics: FrameMetrics, dropCountSinceLastInvocation: Int) {
        if (!recording || metrics.getMetric(FrameMetrics.FIRST_DRAW_FRAME) == 1L) return
        fun ns(id: Int) = metrics.getMetric(id)
        fun ms(vararg ids: Int) = ids.sumOf(::ns) / 1e6
        val android12 = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        val total = ns(FrameMetrics.TOTAL_DURATION)
        val parts = FrameParts(
            ms(FrameMetrics.INPUT_HANDLING_DURATION, FrameMetrics.ANIMATION_DURATION,
                FrameMetrics.LAYOUT_MEASURE_DURATION, FrameMetrics.DRAW_DURATION),
            ms(FrameMetrics.SYNC_DURATION), ms(FrameMetrics.COMMAND_ISSUE_DURATION), ms(FrameMetrics.SWAP_BUFFERS_DURATION),
            if (android12) ms(FrameMetrics.GPU_DURATION) else null)
        // The phases of a frame follow one another from its vsync.
        val start = ns(FrameMetrics.INTENDED_VSYNC_TIMESTAMP)
        val traversal = start + ns(FrameMetrics.UNKNOWN_DELAY_DURATION) + ns(FrameMetrics.INPUT_HANDLING_DURATION) +
            ns(FrameMetrics.ANIMATION_DURATION)
        val drawEnd = traversal + ns(FrameMetrics.LAYOUT_MEASURE_DURATION) + ns(FrameMetrics.DRAW_DURATION)
        val deadline = if (android12) ns(FrameMetrics.DEADLINE) / 1e6 else null
        val frame = Frame(
            ns(FrameMetrics.VSYNC_TIMESTAMP), FrameTime(total / 1e6, deadline, parts), FrameSpan(traversal, drawEnd, start + total),
            dropCountSinceLastInvocation)
        synchronized(frames) { frames += frame }
    }

    // Start keeping the frames drawn from now on.
    fun record() {
        synchronized(frames) { frames.clear() }
        recording = true
    }

    // Stop, and hand over the frames kept. Android reports a frame after
    // it shows, so wait for the last ones first.
    suspend fun stop(): List<Frame> {
        delay(500.milliseconds)
        recording = false
        return synchronized(frames) { frames.toList().also { frames.clear() } }
    }

    fun close() {
        window.removeOnFrameMetricsAvailableListener(this)
        thread.quitSafely()
    }
}
