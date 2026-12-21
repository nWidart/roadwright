package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.os.Build
import android.os.PowerManager
import android.view.Choreographer
import android.view.View
import androidx.core.graphics.withTranslation
import com.playroadwright.game.TrafficRefresh
import com.playroadwright.game.VehiclePose
import com.playroadwright.game.VehicleSprites
import com.playroadwright.game.towns.Camera
import com.playroadwright.junctions.JunctionMap
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.look
import com.playroadwright.map.paint
import kotlin.math.roundToInt
import uniffi.roadwright_native.Status

// Only traffic and signal lamps change between edits. Keep the much larger
// terrain and street drawing in the map underneath this transparent view.
// `blend` says how far the town is into its current step. The map view
// makes it in code, so it needs none of the constructors that a layout
// file asks for.
@SuppressLint("ViewConstructor")
class TrafficView(context: Context, private val blend: () -> Float) : View(context), Choreographer.FrameCallback {
    private val density = resources.displayMetrics.density
    private val lamps = JunctionMap()
    private val vehicles = VehicleLayer()
    private var status: Status? = null
    // The float arrays of the status, or empty ones before the first step.
    // Every reader shares them, so never write to them.
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lights = FloatArray(0)
    private var camera = Camera(0.0, 0.0, 1.0)
    private var animating = false
    private var waiting = false
    private var interval = 0L
    private var paced = 0L
    private var drawn = 0L

    // Drawn over the vehicles in metres, with the same step, zoom and
    // blend, such as the route of an inspected car.
    var above: ((Canvas, Status, Double, Float) -> Unit)? = null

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

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        schedule()
    }

    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility)
        schedule()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        lamps.controls(lights, canvas, camera.zoom.toFloat())
        val blend = blend()
        vehicles.draw(canvas, positions, motion, camera.zoom, blend)
        status?.let { above?.invoke(canvas, it, camera.zoom, blend) }
    }
}

// Draws every vehicle of one step. Use one of these from one thread only.
class VehicleLayer {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
        color = MapArtwork.OUTLINE
    }
    private val pose = VehiclePose()
    private val clip = Rect()
    // Thousands of small vehicles, drawn in one call.
    private val batch = VehicleBatch { canvas, left, top, right, bottom, bus ->
        outline(bottom - top)
        drawBody(canvas, left, top, right, bottom, bus)
    }

    fun draw(canvas: Canvas, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float) {
        if (!canvas.getClipBounds(clip)) return
        clip.inset(-10, -10)
        if (batch.draw(canvas, positions, motion, zoom, blend, clip)) return
        val body = VehiclePose.body(zoom)
        val left = body.minX.toFloat()
        val top = body.minY.toFloat()
        val right = body.maxX.toFloat()
        val bottom = body.maxY.toFloat()
        outline(bottom - top)
        pose.each(
            positions, motion, blend, clip.left.toFloat(), clip.top.toFloat(), clip.right.toFloat(), clip.bottom.toFloat(),
        ) {
            canvas.withTranslation(pose.x, pose.y) {
                rotate(Math.toDegrees(pose.heading.toDouble()).toFloat())
                drawBody(this, left, top, right, bottom, pose.isBus)
                if (pose.brakes(zoom)) {
                    fill.color = BRAKE_LIGHT
                    drawRect(-5.3f, -1.35f, -4.55f, -0.55f, fill)
                    drawRect(-5.3f, 0.55f, -4.55f, 1.35f, fill)
                }
            }
        }
    }

    // The outline width for bodies this tall, in metres.
    private fun outline(height: Float) {
        line.strokeWidth = VehicleSprites.OUTLINE.toFloat() * height
    }

    // One vehicle's body, filled and outlined, in metres. Set the outline
    // width first.
    private fun drawBody(canvas: Canvas, left: Float, top: Float, right: Float, bottom: Float, bus: Boolean) {
        fill.color = if (bus) BUS else CAR
        canvas.drawRect(left, top, right, bottom, fill)
        canvas.drawRect(left, top, right, bottom, line)
    }

    private companion object {
        val CAR = paint(0xf2695c)
        val BUS = paint(0xffd84d)
        val BRAKE_LIGHT = paint(0xff2114)
    }
}
