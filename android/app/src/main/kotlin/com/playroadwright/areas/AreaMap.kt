package com.playroadwright.areas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.text.TextPaint
import android.text.TextUtils
import android.view.MotionEvent
import android.view.View
import android.widget.FrameLayout
import androidx.core.graphics.withSave
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.areas.AreaBorder
import com.playroadwright.game.areas.AreaDraft
import com.playroadwright.game.areas.AreaLabels
import com.playroadwright.game.areas.AreaPlanner
import com.playroadwright.game.areas.MapArea
import com.playroadwright.game.areas.TownPin
import com.playroadwright.game.areas.townPins
import com.playroadwright.game.inspection.IdleTap
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.moved
import com.playroadwright.game.map.viewing
import com.playroadwright.game.map.world
import com.playroadwright.game.towns.Camera
import com.playroadwright.junctions.JunctionMap
import com.playroadwright.map.INK
import com.playroadwright.map.MapShapes
import com.playroadwright.map.OverviewView
import com.playroadwright.map.look
import com.playroadwright.map.paint
import kotlin.math.ceil
import kotlin.math.hypot
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// The planner's own map: the town as it stands, the borders over it, and
// fingers that paint, pan and pinch. Its camera is the planner's, so the
// play view stays where it was. Compose makes it in code, so it needs none
// of the constructors that a layout file asks for. Ported from the iOS
// MapView with a planner.
@SuppressLint("ViewConstructor")
class AreaMapView(
    context: Context,
    private val session: Session,
    private val planner: AreaPlanner,
    private val lots: LotArt,
) : FrameLayout(context) {
    private val density = resources.displayMetrics.density
    // The same pictures of the town as on the play screen. That screen
    // keeps its sharp ones meanwhile, so hold only one more here.
    private val ground = OverviewView(context, lots, kept = 1)
    private val roads = AreaRoads(context, ground, lots)
    private val plan = AreaPlan(context, planner)
    private val fingers = HashMap<Int, Point>()
    private var tap = IdleTap()
    private var shapes: MapShapes? = null
    // The map whose paths are on their way, and the work that lays them out.
    private var building: MapPaths? = null
    private var work: Job? = null
    private var scope: CoroutineScope? = null

    init {
        ground.changed = roads::invalidate
        for (layer in listOf(ground, roads, plan)) addView(layer, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    private val center: Point get() = Point(width / density / 2.0, height / density / 2.0)

    // The planner's camera, or the town's tiles before it has one, as iOS
    // shows them.
    private val viewCamera: Camera
        get() {
            val wide = width / density.toDouble()
            val high = height / density.toDouble()
            return Camera.viewing(
                planner.camera ?: session.camera, null, session.map?.snapshot?.tiles, wide, high, Bounds(0.0, 0.0, wide, high))
        }

    // Show what the planner holds now. Compose runs this again whenever
    // any of it changes.
    fun refresh() {
        build(session.map)
        val camera = viewCamera
        ground.update(shapes, camera)
        roads.update(shapes, camera)
        plan.update(camera)
    }

    // The play screen under this one mostly has the paths of this map. When
    // it is still busy with them, wait on another thread.
    private fun build(map: MapPaths?) {
        if (shapes?.paths === map || map != null && building === map) return
        work?.cancel()
        building = null
        val ready = map?.let(lots.shapes::built)
        if (map == null || ready != null) {
            shapes = ready
            return
        }
        building = map
        work = scope?.launch {
            val made = withContext(Dispatchers.Default) { lots.shapes.of(map) }
            building = null
            shapes = made
            refresh()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        building = null
        if (width > 0) refresh()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        refresh()
    }

    override fun onDetachedFromWindow() {
        fingers.clear()
        endStroke()
        scope?.cancel()
        scope = null
        super.onDetachedFromWindow()
    }

    private fun place(event: MotionEvent, index: Int) =
        Point(event.getX(index) / density.toDouble(), event.getY(index) / density.toDouble())

    // Painting has no click to report: a screen reader uses the bars.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (planner.applying || planner.report == null) return true
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                if (event.actionMasked == MotionEvent.ACTION_DOWN) fingers.clear()
                val index = event.actionIndex
                val at = place(event, index)
                fingers[event.getPointerId(index)] = at
                began(at)
            }
            MotionEvent.ACTION_MOVE -> moved(event)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val index = event.actionIndex
                fingers.remove(event.getPointerId(index))
                ended(place(event, index))
            }
            MotionEvent.ACTION_CANCEL -> {
                fingers.clear()
                endStroke()
            }
        }
        return true
    }

    // One finger paints, or may be a tap. A second one cancels the stroke
    // and moves the map instead.
    private fun began(at: Point) {
        if (fingers.size != 1) {
            endStroke()
            return
        }
        val draft = planner.draft
        if (draft != null && draft.mode != AreaDraft.Mode.PAN) {
            draft.begin(viewCamera.world(at, center))
        } else {
            tap = IdleTap(at)
        }
    }

    private fun moved(event: MotionEvent) {
        if (fingers.isEmpty()) return
        val p = place(event, 0)
        val draft = planner.draft
        if (draft?.cursor != null) {
            fingers[event.getPointerId(0)] = p
            draft.move(viewCamera.world(p, center))
            return
        }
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
        planner.camera = viewCamera.moved(before, after, scale, center)
    }

    // The last finger lifted: end the stroke, or pick the area under a tap.
    private fun ended(at: Point) {
        if (fingers.isNotEmpty()) return
        val point = viewCamera.world(at, center)
        val draft = planner.draft
        if (draft?.cursor != null) {
            draft.move(point)
            val inside = at.x >= 0 && at.y >= 0 && at.x < width / density && at.y < height / density
            draft.finish(cancelled = !inside)
        } else if (draft == null && tap.accepts(at)) {
            planner.report?.hit(point)?.let { planner.selected = it.id }
        }
        tap.cancel()
    }

    private fun endStroke() {
        tap.cancel()
        planner.draft?.finish(cancelled = true)
    }
}

// The raised roads and the signs of the town, over the pictures of its
// ground. No traffic passes under these roads here, so all levels go on at
// once.
@SuppressLint("ViewConstructor")
private class AreaRoads(context: Context, private val ground: OverviewView, lots: LotArt) : View(context) {
    private val density = resources.displayMetrics.density
    private val signs = JunctionMap(lots)
    private var shapes: MapShapes? = null
    private var camera = Camera(0.0, 0.0, 1.0)

    fun update(map: MapShapes?, view: Camera) {
        if (shapes === map && camera == view) return
        shapes = map
        camera = view
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val shapes = shapes ?: return
        canvas.scale(density, density)
        canvas.look(camera, width / density, height / density)
        for (level in shapes.levels) ground.drawDeck(canvas, level)
        signs.controls(shapes.paths.signs, canvas, camera.zoom.toFloat())
    }
}

// The borders, the draft, the brush and the names over the town.
@SuppressLint("ViewConstructor")
private class AreaPlan(context: Context, private val planner: AreaPlanner) : View(context) {
    private val density = resources.displayMetrics.density
    private val fill = Paint()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
    }
    private val pins = AreaPins()
    private var camera = Camera(0.0, 0.0, 1.0)
    // The draft's outline, made again only when its area changes.
    private var draftArea: MapArea? = null
    private var draftBorder: AreaBorder? = null

    // Read everything the planner shows, so Compose sees each change and
    // draws again.
    fun update(view: Camera) {
        camera = view
        val draft = planner.draft
        val area = draft?.area
        if (area !== draftArea) {
            draftArea = area
            draftBorder = area?.let(::AreaBorder)
        }
        draft?.cursor
        draft?.mode
        draft?.brush
        planner.borders
        planner.selected
        planner.markets
        planner.ring
        invalidate()
    }

    // The view in points, and the pins it shows, made once.
    private var bounds = Bounds(0.0, 0.0, 0.0, 0.0)
    private val shown = mutableListOf<TownPin>()

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        bounds = Bounds(0.0, 0.0, w / density.toDouble(), h / density.toDouble())
    }

    override fun onDraw(canvas: Canvas) {
        val draft = planner.draft
        val zoom = camera.zoom.toFloat()
        canvas.scale(density, density)
        shown.clear()
        canvas.withSave {
            look(camera, bounds.width.toFloat(), bounds.height.toFloat())
            for (border in planner.borders) {
                if (border.pin.id == draft?.area?.id) continue
                val active = draft == null && border.pin.id == planner.selected
                border(this, border, active, zoom)
                if (active) shown.add(0, border.pin) else shown += border.pin
            }
            if (draft != null) {
                draftBorder?.let { border(this, it, active = true, zoom) }
                val p = draft.cursor
                if (p != null && draft.brush != AreaDraft.Brush.BOX) {
                    val r = draft.brush.radius.toFloat()
                    line.color = if (draft.mode == AreaDraft.Mode.ERASE) ERASER else Color.WHITE
                    line.strokeWidth = 2 / zoom
                    drawCircle(p.x.toFloat(), p.y.toFloat(), r, line)
                }
            }
        }
        planner.ring?.let { ring(canvas, it) }
        pins.draw(canvas, shown, bounds, camera, planner.markets, planner.ring)
    }

    // The blue ring of the second town, in points, as the web draws it.
    private fun ring(canvas: Canvas, at: Point) {
        val x = (bounds.midX + (at.x - camera.x) * camera.zoom).toFloat()
        val y = (bounds.midY + (at.y - camera.y) * camera.zoom).toFloat()
        for ((colour, width) in listOf(Color.WHITE to 6f, RING to 3f)) {
            line.color = colour
            line.strokeWidth = width
            canvas.drawCircle(x, y, 11f, line)
        }
    }

    private fun border(canvas: Canvas, border: AreaBorder, active: Boolean, zoom: Float) {
        val color = areaColor(border.pin.id)
        fill.color = color
        fill.alpha = if (active) 66 else 31
        for (strip in border.fill) {
            canvas.drawRect(strip.minX.toFloat(), strip.minY.toFloat(), strip.maxX.toFloat(), strip.maxY.toFloat(), fill)
        }
        line.color = color
        line.strokeWidth = (if (active) 3f else 1.5f) / zoom
        canvas.drawLines(border.edge, line)
    }

    private companion object {
        // The red of the iOS system, for the eraser.
        val ERASER = paint(0xff3b30)
        val RING = paint(0x1555a4)
    }
}

// The colour of an area, by its number, as iOS and the web game pick it.
private fun areaColor(id: Long): Int {
    val palette = intArrayOf(0x1555a4, 0x832782, 0x915000, 0x006248, 0xa33635)
    return paint(palette[((id - 1).mod(palette.size.toLong())).toInt()])
}

// The names of towns with a dot where each balances, and gold dots on shops
// with an open market. Labels that would overlap leave only their dots.
// The planner and the play map draw them. Ported from the iOS drawAreaPins.
class AreaPins {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
    }
    private val text = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.DEFAULT_BOLD
        textSize = 13f
    }
    private val frame = RectF()
    // The play map reads the pins once for each map.
    private var read: Pair<MapPaths, List<TownPin>>? = null

    // The play map's view in points, from its middle.
    private var view = Bounds(0.0, 0.0, 0.0, 0.0)

    // The town pins of the play map, on a view with this middle, in points.
    fun draw(canvas: Canvas, map: MapPaths, center: Point, camera: Camera) {
        val pins = read?.takeIf { it.first === map }?.second ?: map.townPins.also { read = map to it }
        if (view.midX != center.x || view.midY != center.y) view = Bounds(0.0, 0.0, center.x * 2, center.y * 2)
        draw(canvas, pins, view, camera)
    }

    // Pins and markets on a canvas that counts in points. The names keep
    // clear of the ring around `focus`.
    fun draw(
        canvas: Canvas, pins: List<TownPin>, bounds: Bounds, camera: Camera, markets: List<Point> = emptyList(),
        focus: Point? = null,
    ) {
        if (pins.isEmpty() && markets.isEmpty()) return
        fun screen(x: Double, y: Double) =
            Point(bounds.midX + (x - camera.x) * camera.zoom, bounds.midY + (y - camera.y) * camera.zoom)
        val points = pins.map { screen(it.x, it.y) }
        val shops = markets.map { screen(it.x, it.y) }.filter(bounds::contains)
        val around = focus?.let { screen(it.x, it.y) }?.let { p ->
            listOf(-8.0, 8.0).flatMap { listOf(Point(p.x + it, p.y), Point(p.x, p.y + it)) }
        }.orEmpty()
        val labels = AreaLabels(bounds, points + shops + around)
        for ((pin, p) in pins.zip(points)) {
            if (!bounds.contains(p)) continue
            val color = areaColor(pin.id)
            dot(canvas, p, color, Color.WHITE)
            val width = minOf(bounds.width - 8, 220.0, ceil(text.measureText(pin.name).toDouble()) + 18)
            val tag = labels.place(p, width) ?: continue
            frame.set(tag.minX.toFloat(), tag.minY.toFloat(), tag.maxX.toFloat(), tag.maxY.toFloat())
            fill.color = paint(0xfffdf5)
            canvas.drawRoundRect(frame, 7f, 7f, fill)
            ring.color = color
            ring.strokeWidth = 1f
            canvas.drawRoundRect(frame, 7f, 7f, ring)
            text.color = color
            val name = TextUtils.ellipsize(pin.name, text, (tag.width - 16).toFloat(), TextUtils.TruncateAt.END)
            val baseline = frame.centerY() - (text.ascent() + text.descent()) / 2
            canvas.drawText(name, 0, name.length, frame.left + 8, baseline, text)
        }
        for (shop in shops) dot(canvas, shop, paint(0xffd84d), paint(INK))
    }

    private fun dot(canvas: Canvas, p: Point, color: Int, outline: Int) {
        fill.color = color
        canvas.drawCircle(p.x.toFloat(), p.y.toFloat(), 5f, fill)
        ring.color = outline
        ring.strokeWidth = 2f
        canvas.drawCircle(p.x.toFloat(), p.y.toFloat(), 5f, ring)
    }
}

// The town names on the play map. It lies under the traffic, as iOS draws
// the names with the map, and draws again only when the map or the camera
// changes, not with each step of traffic. Null hides them while a tool
// draws.
@SuppressLint("ViewConstructor")
class AreaNamesView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val pins = AreaPins()
    private var map: MapPaths? = null
    private var camera = Camera(0.0, 0.0, 1.0)
    private var center = Point(0.0, 0.0)

    fun update(map: MapPaths?, view: Camera) {
        if (map === this.map && view == camera) return
        this.map = map
        camera = view
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        center = Point(w / density / 2.0, h / density / 2.0)
    }

    override fun onDraw(canvas: Canvas) {
        val map = map ?: return
        canvas.scale(density, density)
        pins.draw(canvas, map, center, camera)
    }
}
