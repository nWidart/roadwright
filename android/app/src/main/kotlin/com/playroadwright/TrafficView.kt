package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.os.Build
import android.os.PowerManager
import android.view.Choreographer
import android.view.View
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.TrafficRefresh
import com.playroadwright.game.VehicleLevels
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.scenery.StreetScene
import com.playroadwright.game.towns.Camera
import com.playroadwright.junctions.JunctionMap
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.look
import kotlin.math.roundToInt
import uniffi.roadwright_native.Status

// Only what moves changes between edits: vehicles, people at bus stops and
// signal lamps. Keep the much larger terrain and street drawing in the map
// underneath this transparent view. The raised roads are drawn here too,
// as traffic passes under them, and the signs, which lie over both. `blend` says how far the town is into its
// current step. The map view makes it in code, so it needs none of the
// constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class TrafficView(context: Context, private val lots: LotArt, private val blend: () -> Float) : View(context), Choreographer.FrameCallback {
    private val density = resources.displayMetrics.density
    private val signs = JunctionMap(lots)
    private val vehicles by lazy(LazyThreadSafetyMode.NONE) { VehicleLayer(lots.vehicles) }
    private val shelters by lazy(LazyThreadSafetyMode.NONE) { ShelterLayer(lots.map.shelters, lots.shelters) }
    private val art = MapArtwork(lots)
    private val levels = VehicleLevels()
    private var shapes: MapShapes? = null
    private var streets: StreetScene.Look? = null
    private var status: Status? = null
    // The float arrays of the status, or empty ones before the first step.
    // Every reader shares them, so never write to them.
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lights = FloatArray(0)
    private var raised = FloatArray(0)
    private var camera = Camera(0.0, 0.0, 1.0)
    private var animating = false
    private var waiting = false
    private var interval = 0L
    private var paced = 0L
    private var drawn = 0L

    // Drawn over the vehicles in metres, with the same step, zoom and
    // blend, such as the route of an inspected car.
    var above: ((Canvas, Status, Double, Float) -> Unit)? = null

    // Draws what lies under the vehicles of a level above the ground, in
    // metres at a zoom: the raised roads, and what a tool or a map layer
    // shows on them.
    var below: ((Canvas, Int, Float) -> Unit)? = null

    // Show the shelters and closed buildings of this map, and the parked
    // cars and queues of these streets.
    fun show(next: MapShapes?, look: StreetScene.Look?) {
        if (shapes === next && streets === look) return
        shapes = next
        streets = look
        if (!animating) invalidate()
    }

    // Show this step from this camera. `moving` is true while the town
    // plays and has vehicles: then every frame is drawn.
    fun update(next: Status?, view: Camera, moving: Boolean) {
        val moved = camera != view
        var stepped = false
        camera = view
        if (status !== next) {
            status = next
            positions = next?.positions ?: FloatArray(0)
            motion = next?.motion ?: FloatArray(0)
            lights = next?.lamps ?: FloatArray(0)
            raised = next?.raised ?: FloatArray(0)
            stepped = true
        }
        val stopped = animating && !moving
        animating = moving
        schedule()
        // While traffic moves, the frame callback draws each new step, no
        // more often than the rate allows. Otherwise draw a step now: with
        // no cars, clear the last vehicle and update the lamps. On pause,
        // draw the exact last step, or cars jump at the next pan. A moved
        // camera always draws now, so cars never trail the roads.
        if (stopped || moved || stepped && !animating) invalidate()
    }

    private fun schedule() {
        if (waiting || !animating || !isAttachedToWindow || windowVisibility != VISIBLE) return
        waiting = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    override fun doFrame(frameTimeNanos: Long) {
        waiting = false
        if (!animating) return
        pace(frameTimeNanos)
        // Skip a frame that comes sooner than the rate allows.
        if (frameTimeNanos - drawn >= interval - 1_000_000) {
            drawn = frameTimeNanos
            invalidate()
        }
        schedule()
    }

    // Ask the phone now and then how fast the traffic may be drawn.
    private fun pace(now: Long) {
        if (interval != 0L && now - paced < 1_000_000_000) return
        paced = now
        val power = context.getSystemService(PowerManager::class.java)
        val thermal = if (Build.VERSION.SDK_INT >= 29) power.currentThermalStatus else 0
        val screen = display?.refreshRate?.roundToInt() ?: 0
        interval = (1e9 / TrafficRefresh.range(screen, power.isPowerSaveMode, thermal).maximum).toLong()
    }

    // A sprite in its right size has come.
    private val sharper: () -> Unit = ::postInvalidate

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        for (sprites in listOf(lots.vehicles.painted, lots.shelters.painted)) sprites.watchers += sharper
        schedule()
    }

    override fun onDetachedFromWindow() {
        for (sprites in listOf(lots.vehicles.painted, lots.shelters.painted)) sprites.watchers -= sharper
        super.onDetachedFromWindow()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        schedule()
    }

    override fun onDraw(canvas: Canvas) {
        if (!lots.ready) return
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        val zoom = camera.zoom.toFloat()
        val blend = blend()
        val decks = levels.place(raised, positions.size / VehiclePose.STRIDE, blend)
        vehicles.draw(canvas, positions, motion, camera.zoom, blend, decks)
        streets?.let { vehicles.draw(canvas, it.parked.positions, it.parked.motion, camera.zoom, blend, brakes = false) }
        shapes?.let { map ->
            for (place in map.paths.scenery.closed) map.paths.lots.getOrNull(place)?.let { art.closed(canvas, it.plot) }
            for (level in map.levels) {
                below?.invoke(canvas, level, zoom)
                vehicles.draw(canvas, positions, motion, camera.zoom, blend, decks, level)
            }
            shelters.draw(canvas, streets?.shelters ?: map.shelters, streets?.queues.orEmpty(), zoom, density)
            signs.controls(map.paths.signs, canvas, zoom)
        }
        signs.controls(lights, canvas, zoom)
        status?.let { above?.invoke(canvas, it, camera.zoom, blend) }
    }
}
