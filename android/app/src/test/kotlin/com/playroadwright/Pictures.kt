package com.playroadwright

import android.graphics.Canvas
import android.os.Build
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.AnnotatedString
import androidx.core.graphics.createBitmap
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RobolectricDeviceQualifiers
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.map.OverviewView
import com.playroadwright.towns.showTowns
import java.io.File
import java.time.Duration
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowChoreographer

// Pictures of the app for reviews, drawn on this machine. Robolectric runs
// the real activity with Android's own graphics code, and the host Rust
// library supplies the town. Each picture starts the app afresh, with no
// saved towns, so it opens River crossing as a first launch does.
//
// Extend this class and take pictures by name:
//
//     @Test fun bridge() = picture("bridge") { open(playtest("level-5")) }
//
// scripts/android-shots.sh writes them all to target/mobile/android/shots.
// A method can add to the phone: @Config(qualifiers = "+land") turns it.
@RunWith(RobolectricTestRunner::class)
// The SDK the app targets. Robolectric needs it here as a constant, so
// `app` checks that the two agree.
@Config(sdk = [36], qualifiers = RobolectricDeviceQualifiers.Pixel7)
abstract class Pictures {
    // Start the app, run `setup` and write the screen to `name`.png once
    // the map shows everything that `setup` changed.
    fun picture(name: String, setup: Picture.() -> Unit = {}) = app {
        setup()
        take(name)
    }

    // Start the app afresh, wait for its town, run `body` and close it.
    fun app(body: Picture.() -> Unit) {
        prepared()
        // Draw a frame every 16 ms of the test's clock, as a phone does.
        // Robolectric otherwise draws each frame the moment it is asked
        // for, and traffic, which asks for the next frame as it draws one,
        // would never let the main thread rest.
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(16))
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup()
        var failure: Throwable? = null
        try {
            Picture(activity.get()).use {
                it.settle()
                it.body()
            }
        } catch (error: Throwable) {
            failure = error
            throw error
        } finally {
            // Let the town save, or the next app waits for it. A failure
            // here must not hide the one that came first.
            try {
                activity.pause().stop().destroy()
                Picture.run("the town to save") { PlayModel.closing?.isActive != true }
                // Run what closing left on the main thread, even when the
                // town had nothing to save, as a sandbox. Compose keeps one
                // dispatcher for every test, and a task it lost would stop
                // the next app's state from ever reaching the screen.
                Picture.frames(Duration.ofMillis(16))
            } catch (cleanup: Throwable) {
                if (failure == null) throw cleanup
                failure.addSuppressed(cleanup)
            }
        }
    }

    // Leave two towns with a picture each and show Towns over a third.
    fun Picture.savedTowns() {
        for (level in listOf("level-10", "level-5")) {
            open(playtest(level))
            model.pictures.take()
            settle()
        }
        session.load(Source.Open(session.slots.last().id))
        settle()
        showTowns(model)
        waitFor("a town's people") { it.contains(" people · ") && it.endsWith("KB") }
        Picture.run("the pictures") { session.slots.all { model.pictures.version(it.id) > 0 } }
    }

    // A made-up town as it grows, from android/grown.mjs, such as "level-2".
    fun grown(name: String): ByteArray = File(property("roadwright.assets")).resolveSibling("grown/$name.json").readBytes()

    // Open one of them, paused.
    fun Picture.play(town: String) {
        open(grown(town))
        session.playing = false
        settle()
    }

    // What every picture needs, with what to do when it is missing.
    private fun prepared() {
        val library = File(property("roadwright.hostLibrary"))
        check(library.exists()) { "Run scripts/android.sh first. It builds $library for the pictures." }
        val town = File(property("roadwright.assets"), "River.json")
        check(town.exists()) { "Run scripts/android.sh first. It writes $town for the pictures." }
        val target = property("roadwright.targetSdk").toInt()
        check(Build.VERSION.SDK_INT == target) {
            "Robolectric draws as SDK ${Build.VERSION.SDK_INT}, but the app targets $target. Change @Config(sdk) in Pictures."
        }
        // The save of an earlier app is static. Once one hangs, every later
        // app would wait for it until it gives up.
        check(PlayModel.closing?.isActive != true) {
            "An earlier picture's town never finished saving. Fix the first test that failed."
        }
    }
}

// The app while a picture is set up. Coordinates are in dp from the top
// left of the screen, as the camera counts points.
class Picture(val activity: MainActivity) : AutoCloseable {
    val model: PlayModel get() = activity.model
    val session: Session get() = model.session
    private val density = activity.resources.displayMetrics.density
    private val main = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    override fun close() = main.cancel()

    // Open a town file in place of River crossing.
    fun open(town: ByteArray) {
        // A town that is still loading ignores the next one.
        settle()
        session.load(Source.Import(town))
        settle()
    }

    // Step the town by exactly this many steps. A town hour is 100 steps
    // and a day 2,400. At Normal speed a step takes a twentieth of a second.
    fun step(steps: Int) {
        // A town that plays steps by the real clock, which no two runs share.
        session.playing = false
        settle()
        // A few at a time, so that a busy machine still ends each wait.
        for (part in (1..steps).chunked(100)) {
            session.step(part.size)
            val queue = main.launch { session.waitForInput() }
            run("the town to step") { queue.isCompleted }
        }
        settle()
    }

    // Touch the screen and lift the finger at once.
    fun tap(x: Float, y: Float) = gesture(listOf(x * density to y * density))

    // The same at once, as the second of two quick taps.
    fun tapAtOnce(x: Float, y: Float) = touch(listOf(x * density to y * density))

    // Put a finger down, move it in a straight line and lift it, over about
    // a sixth of a second.
    fun drag(fromX: Float, fromY: Float, toX: Float, toY: Float, steps: Int = 10) =
        gesture((0..steps).map {
            val t = it.toFloat() / steps
            (fromX + (toX - fromX) * t) * density to (fromY + (toY - fromY) * t) * density
        })

    // Hold a finger still on the map until the magnifier shows, run `body`
    // and lift the finger.
    fun hold(x: Float, y: Float, body: () -> Unit) {
        settle()
        val root = activity.window.decorView
        val down = SystemClock.uptimeMillis()
        fun send(action: Int) {
            val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x * density, y * density, 0)
            root.dispatchTouchEvent(event)
            event.recycle()
            frames(Duration.ofMillis(250))
        }
        send(MotionEvent.ACTION_DOWN)
        body()
        send(MotionEvent.ACTION_CANCEL)
        settle()
    }

    // Tap the middle of what Compose shows with this text or description,
    // such as "Play" or "Playback speed".
    fun click(label: String) {
        settle(playing = true)
        val (x, y) = middle(label)
        tap(x, y)
    }

    // The middle of what shows this label.
    fun middle(label: String): Pair<Float, Float> {
        val (view, node) = find(label)
        // Each node as it is, not merged into its button, so that the
        // middle is that of what shows the label.
        val at = IntArray(2).also(view::getLocationOnScreen)
        val bounds = node.boundsInRoot
        // What a list has scrolled out of sight has no bounds left, and a
        // tap there would miss without a word.
        check(!bounds.isEmpty) { "\"$label\" is scrolled out of sight" }
        return (at[0] + bounds.center.x) / density to (at[1] + bounds.center.y) / density
    }

    // Put these words in the one text field on screen, as a keyboard does.
    fun type(text: String) {
        settle()
        val fields = windows().flatMap { it.all() }.filterIsInstance<ViewRootForTest>()
            .flatMap { it.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false) }
            .mapNotNull { it.config.getOrNull(SemanticsActions.SetText) }
        fields.single().action!!(AnnotatedString(text))
        settle()
    }

    // The sheets read the town on the worker's thread, which settle() does
    // not wait for. Wait until the screen shows these words.
    fun waitFor(text: String, match: (String) -> Boolean = { it == text }) {
        run("\"$text\" to show") { activity.window.decorView.showsText(match) }
        settle()
    }

    // Wait for a part of the screen that shows no text.
    fun waitForTag(tag: String) {
        run("the $tag") {
            windows().flatMap { it.all() }.filterIsInstance<ViewRootForTest>().any { compose ->
                compose.updateSemanticsForTest()
                compose.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false)
                    .any { it.config.getOrNull(SemanticsProperties.TestTag) == tag }
            }
        }
        settle()
    }

    // What shows this text or description now, and the view that holds
    // it, without waiting for the town. A test can read its state.
    fun find(label: String): Pair<View, SemanticsNode> {
        val (view, nodes) = windows().asReversed().firstNotNullOfOrNull { root ->
            root.all().filterIsInstance<ViewRootForTest>().firstNotNullOfOrNull { compose ->
                // Compose brings its semantics up to date only when asked.
                compose.updateSemanticsForTest()
                compose.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false)
                    .filter { it.shows(label) && !it.hidden() }.ifEmpty { null }?.let { compose.view to it }
            }
        } ?: error("Nothing on screen shows \"$label\"")
        // Tapping the first of two would hide a wrong label.
        return view to (nodes.singleOrNull() ?: error("${nodes.size} things on screen show \"$label\""))
    }

    // The same for words of which only the start is known.
    fun waitForStart(words: String) = waitFor("$words …") { it.startsWith(words) }

    fun clickStart(words: String) =
        click(words { it.startsWith(words) } ?: error("Nothing on screen starts with \"$words\""))

    // The first text on screen that matches, whole, to pass to `click` or
    // `find` when only the start of it is known.
    fun words(match: (String) -> Boolean): String? = windows().asReversed().firstNotNullOfOrNull { root ->
        root.all().filterIsInstance<ViewRootForTest>().flatMap { compose ->
            compose.updateSemanticsForTest()
            compose.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false).filter { !it.hidden() }
                .flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }
        }.map { it.text }.firstOrNull(match)
    }

    // Run the app until it shows all that was asked of it: no town loading,
    // nothing left in the session's queue, no sheet that still keeps taps
    // off the map, and the map drawn from the current camera with every
    // picture painted.
    fun settle() = settle(playing = false)

    // A town that plays asks for its next step before the last one is done
    // when the machine is busy, so it may never rest. With `playing`, it is
    // enough that it showed everything once.
    private fun settle(playing: Boolean) {
        repeat(20) {
            // The camera and the queue reach the map in the next frame.
            frames(Duration.ofMillis(16))
            val queue = main.launch { session.waitForScreen() }
            run("the town and the map") { queue.isCompleted && ready() }
            // A sharper picture is asked for a moment after the camera
            // stops, and Compose lays out what came with the town.
            frames(Duration.ofMillis(200))
            val plays = playing && session.playing
            if (plays || main.launch { session.waitForScreen() }.isCompleted && ready()) {
                session.error?.let { error("The town showed an error: $it") }
                return
            }
        }
        error("The map kept changing. Pause the town before a picture.")
    }

    // Write the screen to `name`.png in the pictures folder.
    @OptIn(ExperimentalRoborazziApi::class)
    fun take(name: String) {
        require(Regex("[a-z0-9-]+").matches(name)) { "Name pictures with lower-case letters, digits and dashes: $name" }
        settle()
        // The first draw asks for sprites in the size it needs. Wait for them.
        val root = activity.window.decorView
        root.draw(Canvas(createBitmap(root.width, root.height)))
        settle()
        val file = File(property("roadwright.shots"), "$name.png")
        check(!file.exists()) { "Two pictures are named $name" }
        captureScreenRoboImage(file.path)
    }

    // The colour the screen shows at this point, as 0xAARRGGBB.
    fun colour(x: Double, y: Double): Int {
        val root = activity.window.decorView
        val picture = createBitmap(1, 1)
        val canvas = Canvas(picture)
        canvas.translate(-(x * density).toFloat(), -(y * density).toFloat())
        root.draw(canvas)
        return picture.getPixel(0, 0)
    }

    // The map under the play screen, and the view in it that draws the tool
    // and the magnifier.
    val map: MapView get() = activity.window.decorView.all().filterIsInstance<MapView>().single()
    val scene: SceneView get() = activity.window.decorView.all().filterIsInstance<SceneView>().single()

    // The view that draws the map. Compose makes it in its first frame.
    internal val overview: OverviewView get() = overviews.first()

    // The same, and then the one of Towns & districts while that is open.
    internal val overviews: List<OverviewView>
        get() = activity.window.decorView.all().filterIsInstance<OverviewView>().toList()

    // Compose lays out what is new when it draws, and nothing draws here
    // between two pictures. A map without a size would never be painted.
    private fun layOut() = activity.window.decorView.all().filterIsInstance<ViewRootForTest>()
        .forEach { it.measureAndLayoutForTest() }

    private fun ready(): Boolean {
        if (overviews.any { it.width == 0 }) layOut()
        return !session.loading && !model.sheets.leaving && model.pictures.pending == 0 &&
            overviews.isNotEmpty() && overviews.all { it.settled(session.map) } && model.lots.sprites.all { it.idle }
    }

    // Send one finger's path, in pixels on the screen, to the window on top
    // where it starts, a frame apart.
    private fun gesture(path: List<Pair<Float, Float>>) {
        settle(playing = true)
        touch(path)
        settle(playing = true)
    }

    // The same with no wait before or after it.
    private fun touch(path: List<Pair<Float, Float>>) {
        val (x, y) = path.first()
        val root = windows().lastOrNull { it.isShown && it.covers(x, y) }
            ?: error("Nothing on screen at $x, $y pixels")
        val at = IntArray(2).also(root::getLocationOnScreen)
        val down = SystemClock.uptimeMillis()
        fun send(action: Int, point: Pair<Float, Float>) {
            val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action,
                point.first - at[0], point.second - at[1], 0)
            root.dispatchTouchEvent(event)
            event.recycle()
            frames(Duration.ofMillis(16))
        }
        send(MotionEvent.ACTION_DOWN, path.first())
        for (point in path.drop(1)) send(MotionEvent.ACTION_MOVE, point)
        send(MotionEvent.ACTION_UP, path.last())
    }

    internal companion object {
        // Run the main thread, frame by frame, until `done`. The map is
        // painted and the town stepped on other threads, which run at
        // their own pace.
        fun run(what: String, done: () -> Boolean) {
            val deadline = System.nanoTime() + 60_000_000_000
            while (!done()) {
                check(System.nanoTime() < deadline) { "Gave up waiting for $what" }
                frames(Duration.ofMillis(16))
                Thread.sleep(5)
            }
        }

        fun frames(time: Duration) = shadowOf(Looper.getMainLooper()).idleFor(time)
    }
}

// Drag the open sheet up, slowly, until `label` comes into sight. A lazy
// list has not made what it has not shown yet.
internal fun Picture.scrollTo(label: String) =
    scrollTo("\"$label\"") { runCatching { find(label) }.getOrNull()?.second?.boundsInRoot?.isEmpty == false }

// The same for the first text that matches.
internal fun Picture.scrollTo(match: (String) -> Boolean) =
    scrollTo("Those words") { words(match)?.let { !find(it).second.boundsInRoot.isEmpty } == true }

private fun Picture.scrollTo(what: String, shows: () -> Boolean) {
    val screen = activity.resources.configuration
    val x = screen.screenWidthDp / 2f
    repeat(15) {
        if (shows()) return
        drag(x, screen.screenHeightDp * 0.75f, x, screen.screenHeightDp * 0.4f, steps = 30)
    }
    error("$what never came into sight")
}

// A town file from the web game's playtests, such as "level-25".
internal fun playtest(name: String): ByteArray = File(property("roadwright.playtests"), "$name.json").readBytes()

private fun property(name: String): String = checkNotNull(System.getProperty(name)) {
    "Run the pictures with scripts/android-shots.sh. Gradle sets $name."
}

private fun View.showsText(match: (String) -> Boolean): Boolean = when (this) {
    is ViewRootForTest -> {
        updateSemanticsForTest()
        semanticsOwner.getAllSemanticsNodes(mergingEnabled = false).any { node ->
            node.config.getOrNull(SemanticsProperties.Text)?.any { match(it.text) } == true
        }
    }
    is ViewGroup -> (0 until childCount).any { getChildAt(it).showsText(match) }
    else -> false
}

// A word that its button hides from TalkBack, as the Menu button hides
// its own, is not what shows the label: the button is. The unmerged tree
// still holds the word.
private fun SemanticsNode.hidden() = generateSequence(parent) { it.parent }.any { it.config.isClearingSemantics }

private fun SemanticsNode.shows(label: String) =
    config.getOrNull(SemanticsProperties.ContentDescription)?.contains(label) == true ||
        config.getOrNull(SemanticsProperties.Text)?.any { it.text == label } == true

// The root view of every window on screen, from the bottom up: the
// activity, then dialogs and pop-ups. Android hides the list from apps.
private fun windows(): List<View> {
    val global = Class.forName("android.view.WindowManagerGlobal")
    val instance = global.getMethod("getInstance").invoke(null)
    val names = global.getMethod("getViewRootNames").invoke(instance) as Array<*>
    val view = global.getMethod("getRootView", String::class.java)
    return names.map { view.invoke(instance, it) as View }
}

private fun View.covers(x: Float, y: Float): Boolean {
    val at = IntArray(2).also(::getLocationOnScreen)
    return x >= at[0] && y >= at[1] && x < at[0] + width && y < at[1] + height
}

private fun View.all(): Sequence<View> = sequence {
    yield(this@all)
    if (this@all is ViewGroup) for (i in 0 until childCount) yieldAll(getChildAt(i).all())
}
