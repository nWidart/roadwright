package com.playroadwright

import com.playroadwright.game.Camera
import com.playroadwright.game.ClipboardTool
import com.playroadwright.game.Point
import com.playroadwright.game.Source
import com.playroadwright.game.Stroke
import com.playroadwright.game.openClipboard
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

    @Test
    @Config(qualifiers = "+land")
    fun clipboardLandscape() = picture("clipboard-landscape") { select() }

    @Test
    @Config(fontScale = 2f)
    fun clipboardLargestFont() = picture("clipboard-largest-font") { select() }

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
