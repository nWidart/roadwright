package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.view.MotionEvent
import android.view.WindowInsets
import android.widget.FrameLayout
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.playroadwright.game.Bounds
import com.playroadwright.game.Camera
import com.playroadwright.game.IdleTap
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Point
import com.playroadwright.game.Session
import com.playroadwright.game.moved
import com.playroadwright.game.viewing
import kotlin.math.hypot
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// The map under the Compose screen. `refresh` reads what the session
// shows, so Compose runs it again whenever any of that changes.
@Composable
fun TownSurface(session: Session, lots: LotArt, modifier: Modifier = Modifier) {
    AndroidView(factory = { MapView(it, session, lots) }, modifier = modifier, update = { it.refresh() })
}

// Holds the plain views that draw the map, stacked from the ground up, and
// turns fingers into pans and pinches. The camera counts in points, as on
// iOS: one point is one dp. Compose makes it in code, so it needs none of
// the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class MapView(context: Context, private val session: Session, lots: LotArt) : FrameLayout(context) {
    private val density = resources.displayMetrics.density
    private val overview = OverviewView(context, lots)
    private val traffic = TrafficView(context) { session.trafficBlend() }
    private var shapes: MapShapes? = null
    // The map whose shapes are being built, and the work that builds them.
    private var building: MapPaths? = null
    private var work: Job? = null
    private var scope: CoroutineScope? = null
    private var openingFrame: Bounds? = null
    // Where each finger was at the last touch, in points, by pointer id.
    private val fingers = HashMap<Int, Point>()
    private var tap = IdleTap()

    init {
        setBackgroundColor(MapArtwork.GRASS)
        addView(overview, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        addView(traffic, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    private val center: Point get() = Point(width / density / 2.0, height / density / 2.0)

    // The map goes under the bars and the cutout. A new town is fitted
    // into what they leave free.
    private val viewCamera: Camera
        get() {
            val wide = width / density.toDouble()
            val high = height / density.toDouble()
            val bars = ViewCompat.getRootWindowInsets(this)
                ?.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            val safe = if (bars == null) Bounds(0.0, 0.0, wide, high) else Bounds(
                bars.left / density.toDouble(), bars.top / density.toDouble(),
                wide - bars.right / density, high - bars.bottom / density)
            return Camera.viewing(session.camera, openingFrame, session.map?.snapshot?.tiles, wide, high, safe)
        }

    // Show what the session holds now.
    fun refresh() {
        val paths = session.map
        if (session.loading) {
            openingFrame = null
        } else if (openingFrame == null) {
            // Keep the opening scale stable as the player adds roads.
            openingFrame = paths?.openingFrame
        }
        if (shapes?.paths !== paths && building !== paths) build(paths)
        val camera = viewCamera
        val status = session.status
        overview.update(shapes, camera)
        traffic.update(status, camera, session.playing && (status?.vehicles ?: 0u) > 0u)
    }

    // A big town has many paths to build. Build them off the main thread
    // and keep showing the last map until they are ready. Only the first
    // map of a new view is built here and now, so it never opens empty.
    private fun build(paths: MapPaths?) {
        work?.cancel()
        work = null
        building = null
        val scope = scope
        if (paths == null || shapes == null || scope == null) {
            shapes = paths?.let(::MapShapes)
            return
        }
        building = paths
        work = scope.launch {
            val made = withContext(Dispatchers.Default) { MapShapes(paths) }
            // A newer map may have come while these were built.
            if (building !== paths) return@launch
            building = null
            work = null
            shapes = made
            refresh()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        // A build that was cut short when the view left has to start again.
        if (width > 0) refresh()
    }

    override fun onDetachedFromWindow() {
        scope?.cancel()
        scope = null
        work = null
        building = null
        super.onDetachedFromWindow()
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(width, height, oldWidth, oldHeight)
        refresh()
    }

    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        // The bars are known by the next pass of the main thread.
        post { refresh() }
        return super.onApplyWindowInsets(insets)
    }

    private fun place(event: MotionEvent, index: Int) =
        Point(event.getX(index) / density.toDouble(), event.getY(index) / density.toDouble())

    // A tap does nothing yet, so there is no click to report. The
    // inspector gives the map one.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                // The first finger starts afresh. A finger whose lift never
                // came must not block taps and camera saves for good.
                if (event.actionMasked == MotionEvent.ACTION_DOWN) fingers.clear()
                val index = event.actionIndex
                val at = place(event, index)
                fingers[event.getPointerId(index)] = at
                // A finger that stays put may be a tap and must not nudge
                // the map. A second finger makes it a pinch.
                tap = if (fingers.size == 1 && !session.loading) IdleTap(at) else IdleTap()
            }
            MotionEvent.ACTION_MOVE -> move(event)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                fingers.remove(event.getPointerId(event.actionIndex))
                tap.cancel()
                if (fingers.isEmpty()) session.saveCamera()
            }
            MotionEvent.ACTION_CANCEL -> {
                fingers.clear()
                tap.cancel()
            }
        }
        return true
    }

    // One finger pans. Two pan and zoom about the point between them.
    private fun move(event: MotionEvent) {
        if (session.loading) return
        val p = place(event, 0)
        val previous = tap.origin ?: fingers[event.getPointerId(0)] ?: p
        if (tap.accepts(p)) return
        var before = previous
        var after = p
        var scale = 1.0
        if (event.pointerCount > 1) {
            val q = place(event, 1)
            val old = fingers[event.getPointerId(1)] ?: q
            before = Point((previous.x + old.x) / 2, (previous.y + old.y) / 2)
            after = Point((p.x + q.x) / 2, (p.y + q.y) / 2)
            scale = hypot(q.x - p.x, q.y - p.y) / maxOf(1.0, hypot(old.x - previous.x, old.y - previous.y))
        }
        for (index in 0 until event.pointerCount) fingers[event.getPointerId(index)] = place(event, index)
        session.camera = viewCamera.moved(before, after, scale, center)
        // Do not wait for Compose to pass the new camera back.
        refresh()
    }
}
