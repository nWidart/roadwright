package com.playroadwright

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Rect
import android.view.MotionEvent
import android.view.WindowInsets
import android.view.accessibility.AccessibilityManager
import android.widget.FrameLayout
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import com.playroadwright.areas.AreaNamesView
import com.playroadwright.buildings.LocalLots
import com.playroadwright.buildings.LotArt
import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.inspection.IdleTap
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.junctions.JunctionSight
import com.playroadwright.game.junctions.JunctionTool
import com.playroadwright.game.junctions.showing
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.map.moved
import com.playroadwright.game.map.sees
import com.playroadwright.game.map.viewing
import com.playroadwright.game.map.world
import com.playroadwright.game.map.zoomed
import com.playroadwright.game.overlays.MapLayers
import com.playroadwright.game.scenery.StreetScene
import com.playroadwright.game.study.LinkNames
import com.playroadwright.game.study.MapStudy
import com.playroadwright.game.study.ReadingPlace
import com.playroadwright.game.study.Spoken
import com.playroadwright.game.study.busNear
import com.playroadwright.game.study.spoken
import com.playroadwright.game.towns.Camera
import com.playroadwright.inspection.InspectionMarks
import com.playroadwright.land.LandSiteMarks
import com.playroadwright.letters.LetterPinsView
import com.playroadwright.map.MapArtwork
import com.playroadwright.map.MapShapes
import com.playroadwright.map.NewRoads
import com.playroadwright.map.OverviewView
import com.playroadwright.overlays.OverlayView
import com.playroadwright.progression.StreetSketchMarks
import com.playroadwright.study.NoteBubblesView
import com.playroadwright.study.ReadingView
import com.playroadwright.study.RingArt
import kotlin.math.hypot
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.roadwright_native.LostTimeRing

// The test tag of the map's place in the Compose screen.
const val MAP_TAG = "Map"

// The map under the Compose screen. `refresh` reads what the session
// shows, so Compose runs it again whenever any of that changes.
// `covered` says whether a point of the screen, in pixels, is under the
// bars that float over the map.
@Composable
fun TownSurface(
    session: Session,
    partners: Partners,
    inspection: Inspection,
    covered: (Float, Float) -> Boolean,
    modifier: Modifier = Modifier,
    layers: MapLayers? = null,
    streets: StreetScene? = null,
    study: MapStudy? = null,
    bars: () -> List<Bounds> = ::emptyList,
) {
    val lots = LocalLots.current
    // The tag comes first, so that what `modifier` hides from a screen
    // reader cannot hide the tag, and a check can find the map's place in
    // what TalkBack reads.
    AndroidView(
        factory = { MapView(it, session, partners, inspection, lots, covered, layers, streets, study, bars) },
        modifier = Modifier.testTag(MAP_TAG).then(modifier),
        update = { it.refresh() })
}

// Holds the plain views that draw the map, stacked from the ground up, and
// turns fingers into strokes, pans and pinches, as iOS does. The camera
// counts in points, as on iOS: one point is one dp. Compose makes it in
// code, so it needs none of the constructors that a layout file asks for.
@SuppressLint("ViewConstructor")
class MapView(
    context: Context,
    private val session: Session,
    partners: Partners,
    private val inspection: Inspection,
    private val lots: LotArt,
    private val covered: (Float, Float) -> Boolean,
    // The map layer, drawn between the map and the traffic.
    private val layers: MapLayers? = null,
    // The parked cars and the queues at bus stops.
    private val streets: StreetScene? = null,
    // What the map tells beside the open layer.
    private val study: MapStudy? = null,
    // Where the bars are that float over the map, in points.
    private val bars: () -> List<Bounds> = ::emptyList,
) : FrameLayout(context) {
    private val density = resources.displayMetrics.density
    private val overview = OverviewView(context, lots)
    private val names = AreaNamesView(context)
    private val traffic = TrafficView(context, lots) { session.trafficBlend() }
    private val scene = SceneView(context, session, partners, lots)
    // What the inspector draws over the traffic, and the letters above it.
    private val marks = InspectionMarks(inspection)
    private val pins = LetterPinsView(context, inspection)
    private val overlay = OverlayView(context)
    // The worst junctions, and the labels on new roads above everything.
    private val rings = RingArt()
    private val notes = NoteBubblesView(context)
    // What a finger that rests on the map reads, and where the map looked
    // when it came down.
    internal val reading = ReadingView(context)
    private var heldCamera: Camera? = null
    private var watch: Job? = null
    // The first street to copy, over the traffic, and in the scene while
    // the street tool is open.
    private val sketch = StreetSketchMarks(session.streetSketch)
    // The site of a building that the land view shows, in the same places.
    private val site = LandSiteMarks(session.land, minOf(resources.configuration.fontScale, BAR_FONT_SCALE))
    // Draws which way the lanes of highways go, and new roads.
    private val lanes = MapArtwork(lots)
    // Whether a screen reader is on, which may change while the map shows.
    private val listens = context.getSystemService(AccessibilityManager::class.java)
    private val listening = AccessibilityManager.AccessibilityStateChangeListener { post { refresh() } }
    // Roads that were just built, until the pictures of the map have them.
    private var added: NewRoads? = null
    private var showsLanes = false
    // The card the camera last made room for.
    private var shownSheet: Bounds? = null
    private var shownCard: Bounds? = null
    private var shownSight: JunctionSight? = null
    private var shownRoute = false
    // The town the map is named for, for a screen reader.
    private var namedFor: String? = null
    private var shapes: MapShapes? = null
        set(value) {
            if (value !== field) laid = false
            field = value
        }
    // This map had all its paths filled for the magnifier.
    private var laid = false
    // The map whose shapes are being built, and the work that builds them.
    private var building: MapPaths? = null
    private var work: Job? = null
    private var scope: CoroutineScope? = null
    private var openingFrame: Bounds? = null
    // Where each finger was at the last touch, in points, by pointer id.
    private val fingers = HashMap<Int, Point>()
    private var tap = IdleTap()
    private var stroke: Stroke? = null
    // Holding still for a moment aims the start, under the magnifier.
    private var holdAt: Point? = null
    private val hold = Runnable {
        stroke = stroke?.placingPin()
        scene.finger = holdAt
    }
    // Whether the edges are kept from the system back swipe.
    private var guarding = false

    init {
        // Traffic stands still under the tools while a tool is open.
        for (layer in listOf(overview, overlay, names, traffic, scene, notes, pins, reading)) {
            addView(layer, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        }
        overlay.below = ::drawGround
        traffic.below = ::drawLevel
        traffic.over = ::drawOver
        traffic.above = { canvas, status, zoom, blend ->
            drawTop(canvas, zoom.toFloat())
            sketch.draw(canvas)
            site.draw(canvas, zoom)
            marks.draw(canvas, status, zoom, blend)
        }
        overview.changed = {
            // While a newer map is being built, these are its roads.
            if (building == null && overview.showing().paths === shapes?.paths) added = null
            overlay.invalidate()
            traffic.invalidate()
        }
        scene.layer = overlay::drawLevel
        scene.over = ::drawOver
        scene.selected = { canvas, zoom ->
            drawTop(canvas, zoom)
            sketch.draw(canvas)
            site.draw(canvas, zoom.toDouble())
        }
        // A screen reader reads the map as one place, named in `refresh`.
        // These actions zoom and fit it without a pinch, as the iOS 3D
        // camera's buttons do. They do nothing while no town shows.
        ViewCompat.addAccessibilityAction(this, "Zoom in") { _, _ -> zoom(1 / ZOOM_STEP) }
        ViewCompat.addAccessibilityAction(this, "Zoom out") { _, _ -> zoom(ZOOM_STEP) }
        ViewCompat.addAccessibilityAction(this, "Fit town") { _, _ -> showsTown.also { if (it) session.fitTown() } }
        // The same reading as under a finger that rests, for one who cannot
        // see where to put it.
        if (study != null) {
            ViewCompat.addAccessibilityAction(this, "Read what is in the middle") { _, _ -> readMiddle() }
            for ((name, x, y) in LOOKS) ViewCompat.addAccessibilityAction(this, name) { _, _ -> readMiddle(x, y) }
        }
    }

    // What lies on the ground under the map layer: new roads and, for a
    // tool that changes roads, which way the lanes of the highways go.
    private fun drawGround(canvas: Canvas, zoom: Float) {
        added?.let { lanes.roads(canvas, it, zoom, zoom * density) }
        drawLanes(canvas, 0, zoom)
    }

    private fun drawLanes(canvas: Canvas, level: Int, zoom: Float) {
        val map = shapes ?: return
        if (showsLanes) lanes.directions(canvas, map, level, zoom * density)
    }

    // The same under the vehicles of one level of raised roads: the roads,
    // the directions of their lanes and the map layer on them.
    private fun drawLevel(canvas: Canvas, level: Int, zoom: Float) {
        overview.drawDeck(canvas, level)
        drawLanes(canvas, level, zoom)
        overlay.drawLevel(canvas, level, zoom)
    }

    // What the map layer lays over the vehicles on the ground.
    private fun drawOver(canvas: Canvas, level: Int, zoom: Float) {
        if (level == 0) overlay.drawOver(canvas, zoom)
    }

    // What goes over the signs: the worst junctions, as a sign would hide
    // the number of a ring, then the top of the map layer.
    private fun drawTop(canvas: Canvas, zoom: Float) {
        study?.let { rings.draw(canvas, it.marks.rings, zoom) }
        overlay.drawTop(canvas, zoom)
    }

    // New roads that the pictures do not have yet show, for the checks.
    internal val showsNewRoads: Boolean get() = added != null

    private val showsTown: Boolean get() = session.map != null && !session.loading

    private fun zoom(scale: Double): Boolean {
        if (!showsTown) return false
        session.camera = viewCamera.zoomed(scale, center, center)
        refresh()
        session.saveCamera()
        return true
    }

    private val center: Point get() = Point(width / density / 2.0, height / density / 2.0)

    // The screen without the bars and the cutout, in points.
    private val safe: Bounds
        get() {
            val wide = width / density.toDouble()
            val high = height / density.toDouble()
            val bars = ViewCompat.getRootWindowInsets(this)
                ?.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
                ?: return Bounds(0.0, 0.0, wide, high)
            return Bounds(
                bars.left / density.toDouble(), bars.top / density.toDouble(),
                wide - bars.right / density, high - bars.bottom / density)
        }

    // The map goes under the bars and the cutout. A new town is fitted
    // into what they leave free.
    private val viewCamera: Camera
        get() = Camera.viewing(
            session.camera, openingFrame, session.map?.snapshot?.tiles, width / density.toDouble(),
            height / density.toDouble(), safe)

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
        session.shown = camera
        val status = session.status
        overview.update(shapes, camera)
        // The magnifier may open at any time now.
        shapes?.takeIf { session.drawing && !laid }?.let { map ->
            laid = true
            scope?.launch(Dispatchers.Default) { map.lay() }
        }
        layers?.updateOverlayZoom(camera.zoom)
        val sees = camera.sees(width / density.toDouble(), height / density.toDouble())
        study?.field?.look(sees)
        if (overlay.update(layers?.overlay, camera, study?.field?.shown)) traffic.invalidate()
        showMarks(camera, sees)
        streets?.view(sees, camera.zoom)
        traffic.show(shapes, streets?.look)
        val tool = session.tool
        val lanesWanted = tool != null && tool.showsDirections
        if (showsLanes != lanesWanted) {
            showsLanes = lanesWanted
            scene.lanes = lanesWanted
            overlay.invalidate()
            traffic.invalidate()
        }
        // The town names hide while a tool draws.
        names.update(shapes?.paths?.takeUnless { session.drawing }, camera)
        traffic.update(status, camera, session.playing && (status?.vehicles ?: 0u) > 0u)
        scene.safeArea = safe
        scene.update(shapes, camera, status, streets?.look, layers?.shownLayer)
        // Ask both, so that neither misses its change.
        val sketched = sketch.changed() or site.changed()
        if (sketched) scene.invalidate()
        if (marks.changed() || sketched) traffic.invalidate()
        // Pins hide while a tool is open.
        pins.isVisible = session.tool == null && !session.loading
        if (pins.isVisible) pins.update(camera, center)
        if (!session.loading) revealSelection(camera)
        revealSite()
        revealJunction()
        guardEdges(session.drawing)
        // Name it again only when the town changes, not at every step.
        val town = session.slots.firstOrNull()?.title?.takeIf { paths != null && !session.loading }
        if (contentDescription == null || town != namedFor) {
            namedFor = town
            contentDescription = if (town == null) "Map" else "Map of $town"
        }
    }

    // What a still finger can ask about. Letters and buses have a tap.
    private fun readable(): Pair<Point, Double>? {
        val finger = study?.held?.finger ?: return null
        val camera = viewCamera
        if (session.tool != null || session.loading || inspection.letters.hit(finger, camera, center) != null) return null
        val place = camera.world(finger, center)
        return (place to camera.zoom).takeUnless { session.status?.busNear(place, camera.zoom) == true }
    }

    private fun showReading(camera: Camera) {
        val held = study?.held ?: return
        // A map that moves by itself takes the reading away.
        if (held.finger != null && camera != heldCamera) held.stop()
        val edge = safe.inset(8.0, 8.0)
        reading.update(held.reading, held.finger, camera, ReadingPlace.room(safe, bars()), edge)
    }

    // Move the map by these shares of a third of the screen, then say what
    // is in the middle.
    private fun readMiddle(x: Int = 0, y: Int = 0): Boolean {
        val held = study?.held ?: return false
        if (!showsTown || session.tool != null) return false
        if (x != 0 || y != 0) {
            inspection.stopFollowing()
            val from = viewCamera
            session.camera = Camera(
                from.x + x * width / density / 3 / from.zoom, from.y + y * height / density / 4 / from.zoom, from.zoom)
            refresh()
            session.saveCamera()
        }
        val camera = viewCamera
        scope?.launch {
            val words = held.ask(Point(camera.x, camera.y), camera.zoom)?.spoken ?: "Nothing here"
            @Suppress("DEPRECATION") // The answer to what the player just asked for.
            announceForAccessibility(words)
        }
        return true
    }

    private var shownRings: List<LostTimeRing> = emptyList()

    // The rings go with the traffic. The labels keep off the bars.
    private fun showMarks(camera: Camera, sees: Bounds) {
        val marks = study?.marks ?: return
        marks.look()
        if (marks.rings !== shownRings) {
            shownRings = marks.rings
            traffic.invalidate()
        }
        showReading(camera)
        val said = marks.notes(camera.zoom)
        val lots = if (said.isEmpty()) emptyList() else session.map?.lots.orEmpty().filter { sees.intersects(it.bounds) }
        notes.update(said, marks.most(camera.zoom), camera, bars() + listOfNotNull(reading.place)) { box -> lots.any { it.bounds.intersects(box) } }
        speak(camera)
    }

    // The list for a screen reader is only made while one is on.
    private fun speak(camera: Camera) {
        val study = study ?: return
        val spoken = if (!listens.isEnabled || session.tool != null || session.loading) emptyList() else Spoken.of(
            study.marks.rings, LinkNames.spoken(layers?.overlay?.captions.orEmpty()), notes.said, camera,
            width / density.toDouble(), height / density.toDouble())
        if (spoken != study.spoken) study.spoken = spoken
    }

    // Move the camera once when the card appears or grows, so it does not
    // cover what it is about. Leave later pans alone.
    private fun revealSelection(camera: Camera) {
        val sheet = inspection.inspector.sheet
        val routeOnly = inspection.inspector.routeOnly
        if (shownSheet == sheet && shownRoute == routeOnly) return
        shownSheet = sheet
        shownRoute = routeOnly
        if (sheet == null) return
        val next = inspection.revealing(camera, center, inView(sheet))
        if (next == camera) return
        val request = inspection.inspector.request
        post {
            if (inspection.inspector.request == request && shownSheet == sheet && fingers.isEmpty() && viewCamera == camera) {
                session.camera = next
            }
        }
    }

    // Bring the picked junction out from under its panel, once.
    private fun revealJunction() {
        val sight = (session.tool as? JunctionTool)?.sight
        if (shownSight == sight) return
        shownSight = sight
        val site = session.map?.snapshot?.junctions?.firstOrNull { it.node == sight?.node } ?: return
        post {
            if (shownSight != sight || sight == null || fingers.isNotEmpty() || width == 0) return@post
            val camera = viewCamera
            val next = camera.showing(sight.copy(sheet = inView(sight.sheet)), Point(site.x.toDouble(), site.y.toDouble()), center)
            if (next != camera) session.camera = next
        }
    }

    // Keep the site that the land view shows clear of its card.
    private fun revealSite() {
        val card = session.land.card
        if (shownCard == card) return
        shownCard = card
        if (card != null) post { if (shownCard == card && fingers.isEmpty()) session.land.fit(inView(card), center) }
    }

    // A box of the window in points, from the corner of this view.
    private fun inView(box: Bounds): Bounds {
        val origin = IntArray(2).also(::getLocationInWindow)
        return box.offset(-origin[0] / density.toDouble(), -origin[1] / density.toDouble())
    }

    // A stroke that starts at the left or right edge would go back instead
    // of drawing. Android keeps at most 200 dp of each edge for an app, so
    // keep the middle of the map, where strokes start.
    private fun guardEdges(drawing: Boolean) {
        if (guarding == drawing) return
        guarding = drawing
        if (!drawing || width == 0) {
            ViewCompat.setSystemGestureExclusionRects(this, emptyList())
            return
        }
        val edges = ViewCompat.getRootWindowInsets(this)?.getInsets(WindowInsetsCompat.Type.systemGestures())
        val left = maxOf(edges?.left ?: 0, 1)
        val right = maxOf(edges?.right ?: 0, 1)
        val half = (100 * density).toInt()
        val middle = height / 2
        ViewCompat.setSystemGestureExclusionRects(
            this, listOf(Rect(0, middle - half, left, middle + half), Rect(width - right, middle - half, width, middle + half)))
    }

    // A big town has many paths to build. Build them off the main thread
    // and keep showing the last map until they are ready. Only the first
    // map of a new view is built here and now, so it never opens empty,
    // unless that has to wait for the art or for Rust.
    private fun build(paths: MapPaths?) {
        work?.cancel()
        work = null
        building = null
        val scope = scope
        if (paths == null || shapes == null && lots.ready && paths.scenery.ready) {
            shapes = paths?.let(lots.shapes::of)
            overlay.invalidate()
            return
        }
        // It starts again when the view is back.
        if (scope == null) return
        building = paths
        // The pictures take a moment. Show a new road at once.
        val shown = overview.showing().paths?.takeIf { it.scenery.country === paths.scenery.country }
        added = shown?.let(paths::roadsSince)?.takeIf { it.isNotEmpty() }?.let { NewRoads(it, lots.map) }
        overlay.invalidate()
        work = scope.launch {
            val made = withContext(Dispatchers.Default) {
                // Rust can work on the scenery while the roads are laid out.
                launch { paths.scenery.prepare() }
                lots.shapes.of(paths)
            }
            // A newer map may have come while these were built.
            if (building !== paths) return@launch
            building = null
            work = null
            shapes = made
            overlay.invalidate()
            refresh()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        listens.addAccessibilityStateChangeListener(listening)
        // A build that was cut short when the view left has to start again.
        if (width > 0) refresh()
        if (!lots.ready) scope?.launch {
            withContext(Dispatchers.Default) { lots.warm() }
            overview.invalidate()
            traffic.invalidate()
        }
    }

    override fun onDetachedFromWindow() {
        // A turn of the phone in the middle of a stroke builds nothing and
        // leaves no preview behind.
        listens.removeAccessibilityStateChangeListener(listening)
        fingers.clear()
        study?.held?.end()
        endStroke()
        scope?.cancel()
        scope = null
        work = null
        building = null
        super.onDetachedFromWindow()
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(width, height, oldWidth, oldHeight)
        guarding = false
        refresh()
    }

    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        // The bars are known by the next pass of the main thread.
        guarding = false
        post { refresh() }
        return super.onApplyWindowInsets(insets)
    }

    private fun place(event: MotionEvent, index: Int) =
        Point(event.getX(index) / density.toDouble(), event.getY(index) / density.toDouble())

    // A tap picks what lies under the finger, which a screen reader
    // cannot aim at, so there is no click to report.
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
                began(at)
            }
            MotionEvent.ACTION_MOVE -> moved(event)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val index = event.actionIndex
                fingers.remove(event.getPointerId(index))
                ended(place(event, index), event.getX(index), event.getY(index))
            }
            MotionEvent.ACTION_CANCEL -> {
                fingers.clear()
                study?.held?.end()
                endStroke()
            }
        }
        return true
    }

    // Once a second finger lands, neither finger can lay road until both
    // have lifted. This also covers a pinch with very little motion.
    private fun began(at: Point) {
        study?.held?.end()
        watch?.cancel()
        if (fingers.size == 1 && !session.drawing && !session.loading) {
            // A finger that stays put may be a tap and must not nudge the map.
            tap = IdleTap(at)
            if (session.tool == null) study?.held?.let { held ->
                heldCamera = viewCamera
                held.down(at, fingers.size)
                watch = scope?.launch { held.watch(ground = ::readable) }
            }
            return
        }
        if (fingers.size != 1 || !session.drawing || session.loading) {
            endStroke()
            return
        }
        val camera = viewCamera
        val input = Stroke(camera.world(at, center), camera.zoom)
        stroke = input
        session.touch(input, ended = false)
        holdAt = at
        postDelayed(hold, HOLD_MS)
    }

    private fun moved(event: MotionEvent) {
        if (session.loading || fingers.isEmpty()) return
        val p = place(event, 0)
        val input = stroke
        if (input != null && session.drawing) {
            fingers[event.getPointerId(0)] = p
            val next = input.moved(viewCamera.world(p, center))
            stroke = next
            if (next.dragged) {
                removeCallbacks(hold)
                scene.finger = p
            }
            session.touch(next, ended = false)
            return
        }
        // One finger draws while a tool is open. Two still move the map.
        if (session.drawing && event.pointerCount < 2) {
            fingers[event.getPointerId(0)] = p
            return
        }
        study?.held?.moved(p)
        val previous = tap.origin ?: fingers[event.getPointerId(0)] ?: p
        if (tap.accepts(p)) return
        inspection.stopFollowing()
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

    // `x` and `y` are where the finger left, in pixels.
    private fun ended(at: Point, x: Float, y: Float) {
        // A finger that got its reading is no tap.
        if (study?.held?.end() == true) tap.cancel()
        if (fingers.isEmpty() && tap.accepts(at)) {
            tap.cancel()
            // With no tool open, a tap inspects what is under the finger. A
            // tool that does not draw takes it, as the iOS bus tool does. A
            // tap over a bar is the bar's.
            if (x >= 0 && y >= 0 && x < width && y < height && !covered(x, y)) {
                val camera = viewCamera
                if (session.tool == null) {
                    inspection.tap(at, camera, center)
                } else if (!session.drawing) {
                    session.tap(Stroke(camera.world(at, center), camera.zoom))
                }
            }
            return
        }
        val input = stroke
        if (input == null || !session.drawing) {
            if (fingers.isEmpty()) session.saveCamera()
            endStroke()
            return
        }
        // Lifting off the map or over a bar cancels the stroke.
        if (x < 0 || y < 0 || x >= width || y >= height || covered(x, y)) {
            endStroke()
            return
        }
        val last = input.moved(viewCamera.world(at, center))
        endStroke(cancelled = false)
        session.touch(last, ended = true)
    }

    private fun endStroke(cancelled: Boolean = true) {
        tap.cancel()
        removeCallbacks(hold)
        holdAt = null
        scene.finger = null
        if (cancelled && stroke != null) session.cancelTouch(navigating = fingers.size > 1)
        stroke = null
    }

    internal companion object {
        // How long a finger holds still before it aims instead of drawing.
        private const val HOLD_MS = 185L

        // How far one Zoom out goes, as on iOS. Zoom in undoes it.
        const val ZOOM_STEP = 0.7

        // How a screen reader looks around, and which way the map goes.
        private val LOOKS = listOf(
            Triple("Look left", -1, 0), Triple("Look right", 1, 0), Triple("Look up", 0, -1), Triple("Look down", 0, 1))
    }
}
