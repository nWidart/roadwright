package com.playroadwright

import android.os.SystemClock
import android.view.MotionEvent
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.playroadwright.game.Source
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.clipboard.ClipboardTool
import com.playroadwright.game.roads.clipboard.openClipboard
import com.playroadwright.game.towns.Camera
import java.io.File
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.DelicateCoroutinesApi
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.GlobalScope
import kotlinx.coroutines.launch
import org.junit.Test
import org.robolectric.annotation.Config

// The clipboard: a box over the west bank of River crossing, with one
// road and five homes, then a copy of it pasted across the river in a
// copy of the town with no deck. Points are in metres on the map.
class ClipboardPictures : Pictures() {
    @Test fun clipboardOpen() = picture("clipboard-open") { session.openClipboard() }

    // The road catalogue's Tools tab holds Copy area, as on iOS.
    @Test fun clipboardToolsCard() = picture("clipboard-tools-card") {
        click("Roads")
        click("Tools")
        find("Copy area")
    }

    // The card opens the clipboard and closes the catalogue.
    @Test fun clipboardFromToolsCard() = picture("clipboard-from-tools-card") {
        click("Roads")
        click("Tools")
        click("Copy area")
        settle()
        check(session.tool is ClipboardTool) { "Copy area did not open the clipboard" }
        check(runCatching { find("Copy area") }.isFailure) { "the catalogue stayed open" }
    }

    // The first of two corners is tapped.
    @Test fun clipboardCorner() = picture("clipboard-corner") {
        session.openClipboard()
        lift(Stroke(Point(195.0, 590.0), zoom))
    }

    @Test fun clipboardSelection() = picture("clipboard-selection") { select() }

    // Roads off: the box takes only the homes.
    @Test fun clipboardBuildingsOnly() = picture("clipboard-buildings-only") {
        select()
        click("Roads")
    }

    @Test fun clipboardCutQuestion() = picture("clipboard-cut-question") {
        select()
        click("Cut")
    }

    // After Copy the tool pastes. Green: the copy fits here.
    @Test fun clipboardPasting() = picture("clipboard-pasting") {
        copy()
        lift(Stroke(Point(500.0, 400.0), zoom))
    }

    // Red, with the reason above the bar: the copy does not fit here.
    @Test fun clipboardPasteRefused() = picture("clipboard-paste-refused") {
        copy()
        lift(Stroke(Point(122.0, 400.0), zoom))
    }

    @Test fun clipboardPasted() = picture("clipboard-pasted") {
        copy()
        lift(Stroke(Point(500.0, 400.0), zoom))
        click("Paste")
    }

    // Back to selecting, with Paste previous copy beside the filters.
    @Test fun clipboardPasteAgain() = picture("clipboard-paste-again") {
        copy()
        click("New selection")
    }

    // While a paste waits, the whole bar is off, as on iOS: Back does
    // nothing and makes no sound.
    @Test fun clipboardBusy() = app {
        copy()
        lift(Stroke(Point(500.0, 400.0), zoom))
        val tool = session.tool as ClipboardTool
        val cues = mutableListOf<Cue>()
        val play = session.cue
        session.cue = { cues += it; play(it) }
        holdingWorker {
            tool.pasteArea()
            Picture.frames(Duration.ofMillis(100))
            check(tool.busy) { "the paste did not wait" }
            takeNow("clipboard-busy")
            press("Back")
            check(Cue.CLOSE !in cues) { "Back played its sound while the paste waited" }
        }
        settle()
        check(session.tool === tool && !tool.busy && session.canUndo) { "the paste did not happen" }
    }

    @Test
    @Config(qualifiers = "+land")
    fun clipboardLandscape() = picture("clipboard-landscape") { select() }

    @Test
    @Config(fontScale = 2f)
    fun clipboardLargestFont() = picture("clipboard-largest-font") { select() }

    // Keep the town's worker from running, so a queued edit waits, then
    // let it go. Every thread of the default dispatcher waits here.
    @OptIn(DelicateCoroutinesApi::class)
    private fun holdingWorker(body: () -> Unit) {
        // As many threads as the dispatcher has, counted as kotlinx
        // counts them.
        val threads = System.getProperty("kotlinx.coroutines.scheduler.core.pool.size")?.toInt()
            ?: Runtime.getRuntime().availableProcessors().coerceAtLeast(2)
        val started = CountDownLatch(threads)
        val release = CountDownLatch(1)
        repeat(threads) {
            GlobalScope.launch(Dispatchers.Default) {
                started.countDown()
                release.await()
            }
        }
        check(started.await(60, TimeUnit.SECONDS)) { "the default dispatcher never freed its threads" }
        try {
            body()
        } finally {
            release.countDown()
        }
    }

    // Take a picture as take() does, but without waiting for the town,
    // which waits for the worker.
    private fun takeNow(name: String) {
        require(Regex("[a-z0-9-]+").matches(name)) { "Name pictures with lower-case letters, digits and dashes: $name" }
        val file = File(checkNotNull(System.getProperty("roadwright.shots")), "$name.png")
        check(!file.exists()) { "Two pictures are named $name" }
        captureScreenRoboImage(file.path)
    }

    // Tap what shows this label without waiting for the town, as click()
    // does, since the town waits for the worker.
    private fun Picture.press(label: String) {
        val (view, node) = find(label)
        val at = IntArray(2).also(view::getLocationOnScreen)
        check(at[0] == 0 && at[1] == 0) { "\"$label\" is not in the main window" }
        val x = node.boundsInRoot.center.x
        val y = node.boundsInRoot.center.y
        val down = SystemClock.uptimeMillis()
        for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
            view.rootView.dispatchTouchEvent(event)
            event.recycle()
            Picture.frames(Duration.ofMillis(16))
        }
    }

    private val Picture.zoom: Double get() = session.camera?.zoom ?: 1.0

    // A finger lifts, on the map.
    private fun Picture.lift(stroke: Stroke) {
        session.touch(stroke, ended = true)
        settle()
    }

    // Drag a box over the west bank.
    private fun Picture.select() {
        session.camera = Camera(220.0, 420.0, 1.1)
        session.openClipboard()
        lift(Stroke(Point(195.0, 590.0), zoom).moved(Point(10.0, 200.0)))
    }

    // Copy the box in a copy of the town with no deck, so the homes can
    // be pasted, and show both banks.
    private fun Picture.copy() {
        session.load(Source.Unlimited)
        settle()
        select()
        click("Copy")
        check((session.tool as ClipboardTool).pasting)
        session.camera = Camera(300.0, 400.0, 0.62)
        settle()
    }
}
