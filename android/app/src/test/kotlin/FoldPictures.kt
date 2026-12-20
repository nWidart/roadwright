package com.playroadwright

import androidx.window.layout.FoldingFeature
import androidx.window.testing.layout.FoldingFeature
import androidx.window.testing.layout.TestWindowLayoutInfo
import androidx.window.testing.layout.WindowLayoutInfoPublisherRule
import com.playroadwright.game.MapLayer
import com.playroadwright.game.Point
import com.playroadwright.game.Stroke
import com.playroadwright.game.Town
import com.playroadwright.game.street
import java.io.File
import java.util.UUID
import org.junit.Assert.assertNotNull
import org.junit.Rule
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.InspectionRequest

// A Pixel Fold half open. Held like a book, the hinge runs down the
// middle and everything keeps to the right half. Lying on a table, the
// hinge runs across: the level and the balance keep above it, the rest
// below. Robolectric cannot fold, so a fake fold stands in.
class FoldPictures : Pictures() {
    @get:Rule val publisher = WindowLayoutInfoPublisherRule()

    private fun Picture.fold(orientation: FoldingFeature.Orientation) {
        val hinge = FoldingFeature(activity, state = FoldingFeature.State.HALF_OPENED, orientation = orientation)
        publisher.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(hinge)))
        settle()
    }

    private fun Picture.book() = fold(FoldingFeature.Orientation.VERTICAL)

    private fun Picture.tabletop() = fold(FoldingFeature.Orientation.HORIZONTAL)

    // The card of a home, as a tap on it shows.
    private fun Picture.card() {
        model.inspection.inspect(InspectionRequest.Map(115f, 305f, 16f))
        settle()
        assertNotNull(model.inspection.inspector.detail)
    }

    // The street tool with its pin, in River crossing with every road
    // unlocked, so the height bar shows at the side.
    private fun Picture.street() {
        val town = Town.open(UUID.randomUUID(), File(System.getProperty("roadwright.assets"), "River.json").readBytes())
        town.game.unlockTools()
        open(town.export())
        session.street()
        settle()
        session.touch(Stroke(Point(130.0, 400.0), session.camera?.zoom ?: 1.0), ended = true)
        settle()
    }

    @Test @Config(qualifiers = BOOK) fun bookMap() = picture("fold-book-map") { book() }
    @Test @Config(qualifiers = BOOK) fun bookCard() = picture("fold-book-card") { book(); card() }
    @Test @Config(qualifiers = BOOK) fun bookMenu() = picture("fold-book-menu") { book(); click("Menu") }
    @Test @Config(qualifiers = BOOK) fun bookRoads() = picture("fold-book-roads") { book(); click("Roads") }
    @Test @Config(qualifiers = BOOK) fun bookStreet() = picture("fold-book-street") { street(); book() }

    // A dialog and Towns & districts keep off the hinge too.
    @Test @Config(qualifiers = BOOK) fun bookDialog() = picture("fold-book-dialog") {
        book()
        click("Menu")
        click("Saved games")
        click("Rename town")
    }

    // With a larger display size, the half is narrower than the dialog
    // would be. It keeps a margin on both sides.
    @Test @Config(qualifiers = LARGE) fun bookDialogLarge() = picture("fold-book-dialog-large") {
        book()
        click("Menu")
        click("Saved games")
        click("Rename town")
    }

    @Test @Config(qualifiers = BOOK) fun bookAreas() = picture("fold-book-areas") {
        book()
        click("Menu")
        click("Towns & districts")
    }

    @Test @Config(qualifiers = TABLE) fun tabletopDialog() = picture("fold-tabletop-dialog") {
        tabletop()
        click("Menu")
        click("Saved games")
        click("Rename town")
    }

    // The key of a map layer keeps above the hinge, and scrolls there.
    @Test @Config(qualifiers = TABLE) fun tabletopLayer() = picture("fold-tabletop-layer") {
        open(playtest("level-5"))
        model.progress.layers.showLayer(MapLayer.CONGESTION)
        tabletop()
    }

    @Test @Config(qualifiers = TABLE) fun tabletopMap() = picture("fold-tabletop-map") { tabletop() }
    @Test @Config(qualifiers = TABLE) fun tabletopCard() = picture("fold-tabletop-card") { tabletop(); card() }
    @Test @Config(qualifiers = TABLE) fun tabletopMenu() = picture("fold-tabletop-menu") { tabletop(); click("Menu") }
    @Test @Config(qualifiers = TABLE) fun tabletopRoads() = picture("fold-tabletop-roads") { tabletop(); click("Roads") }
    @Test @Config(qualifiers = TABLE) fun tabletopStreet() = picture("fold-tabletop-street") { street(); tabletop() }

    private companion object {
        // The inner screen of a Pixel Fold, held like a book.
        const val BOOK = "w841dp-h701dp-land-420dpi"
        // The same, turned to lie on a table with the hinge across.
        const val TABLE = "w701dp-h841dp-port-420dpi"
        // The book, with the display size two steps up.
        const val LARGE = "w673dp-h561dp-land-525dpi"
    }
}
