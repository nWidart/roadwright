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
import com.playroadwright.game.Camera
import com.playroadwright.game.TrafficRefresh
import com.playroadwright.game.VehiclePose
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
    // The lists of the status as plain floats. Rust hands each number over
    // as an object of its own, which is slow to read for every frame.
    private var positions = FloatArray(0)
    private var motion = FloatArray(0)
    private var lights = FloatArray(0)
    private var camera = Camera(0.0, 0.0, 1.0)
    private var animating = false
    private var waiting = false
    private var interval = 0L
    private var paced = 0L
    private var drawn = 0L

    // Show this step from this camera. `moving` is true while the town
    // plays and has vehicles: then every frame is drawn.
    fun update(next: Status?, view: Camera, moving: Boolean) {
        var changed = camera != view
        camera = view
        if (status !== next) {
            status = next
            positions = next?.positions?.toFloatArray() ?: FloatArray(0)
            motion = next?.motion?.toFloatArray() ?: FloatArray(0)
            lights = next?.lamps?.toFloatArray() ?: FloatArray(0)
            changed = true
        }
        val stopped = animating && !moving
        animating = moving
        schedule()
        // While traffic moves, the frame callback draws each new step, no
        // more often than the rate allows. Otherwise draw now: with no cars,
        // clear the last vehicle and update the lamps. On pause, draw the
        // exact last step, or cars jump at the next pan.
        if (stopped || changed && !animating) invalidate()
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
        val zoom = camera.zoom.toFloat()
        canvas.scale(density, density)
        canvas.translate(width / density / 2, height / density / 2)
        canvas.scale(zoom, zoom)
        canvas.translate(-camera.x.toFloat(), -camera.y.toFloat())
        lamps.controls(lights, canvas, zoom)
        vehicles.draw(canvas, positions, motion, camera.zoom, blend())
    }
}

// Draws every vehicle of one step. Use one of these from one thread only.
class VehicleLayer {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
        color = MapArtwork.INK
    }
    private val pose = VehiclePose()
    private val clip = Rect()

    fun draw(canvas: Canvas, positions: FloatArray, motion: FloatArray, zoom: Double, blend: Float) {
        if (!canvas.getClipBounds(clip)) return
        clip.inset(-10, -10)
        val body = VehiclePose.body(zoom)
        val left = body.minX.toFloat()
        val top = body.minY.toFloat()
        val right = body.maxX.toFloat()
        val bottom = body.maxY.toFloat()
        line.strokeWidth = 0.3f * (bottom - top)
        for (i in 0..positions.size - VehiclePose.STRIDE step VehiclePose.STRIDE) {
            pose.place(positions, motion, i, blend)
            if (pose.x < clip.left || pose.x > clip.right || pose.y < clip.top || pose.y > clip.bottom) continue
            canvas.withTranslation(pose.x, pose.y) {
                rotate(Math.toDegrees(pose.heading.toDouble()).toFloat())
                fill.color = if (pose.isBus) BUS else CAR
                drawRect(left, top, right, bottom, fill)
                drawRect(left, top, right, bottom, line)
                if (pose.brakes(zoom)) {
                    fill.color = BRAKE_LIGHT
                    drawRect(-5.3f, -1.35f, -4.55f, -0.55f, fill)
                    drawRect(-5.3f, 0.55f, -4.55f, 1.35f, fill)
                }
            }
        }
    }

    private companion object {
        val CAR = paint(0xf2695c)
        val BUS = paint(0xffd84d)
        val BRAKE_LIGHT = paint(0xff2114)
    }
}
