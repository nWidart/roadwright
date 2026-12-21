package com.playroadwright

import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.roads.street
import org.junit.Assert.assertNotNull
import uniffi.roadwright_native.InspectionRequest

// Steps the shape and fold pictures share.

// The inner screen of a Pixel Fold, open flat or held like a book.
const val FOLD_INNER = "w841dp-h701dp-land-420dpi"

// The card of a home, as a tap on it shows.
internal fun Picture.homeCard() {
    model.inspection.inspect(InspectionRequest.Map(115f, 305f, 16f))
    settle()
    assertNotNull(model.inspection.inspector.detail)
}

// The street tool with its pin, after one tap on the map.
internal fun Picture.pinStreet() {
    session.street()
    settle()
    session.touch(Stroke(Point(130.0, 400.0), session.camera?.zoom ?: 1.0), ended = true)
    settle()
}

// The saved games, from the menu.
internal fun Picture.savedGames() {
    click("Menu")
    click("Saved games")
}
