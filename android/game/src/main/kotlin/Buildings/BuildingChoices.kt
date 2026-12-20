package com.playroadwright.game

import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite

// What the building catalogue shows of each model. Ported from the iOS
// BuildingTool.swift.

// A model with no cards left in the deck stays on the map but cannot be
// placed.
val BuildingChoice.available: Boolean get() = remaining != 0u

val BuildingChoice.shortName: String
    get() = name.replace(" residential", " home").replace(" commercial", " shop")

// Shops have two capacities. Producers show terrain and workers, or
// workers and the recipe. Keep the full facts for TalkBack.
val BuildingChoice.summary: String
    get() = facts.split(" · ").take(if (kind == 1u || kind == 3u) 2 else 1).joinToString("\n")

// Let the magnifier leave a clear view from the finger to each building
// that would spoil the site. `screen` turns metres into points.
fun BuildingSite.sourceLines(finger: Point, screen: (Point) -> Point): List<List<Point>> =
    sources.filter { it.active }.map { listOf(finger, screen(Point(it.x.toDouble(), it.y.toDouble()))) }

// The building catalogue as the town has it now: every model, and how
// many cards of each the deck has left. It waits for what is queued
// before it. Empty when no town is open.
suspend fun Session.buildingChoices(): List<BuildingChoice> {
    var choices = emptyList<BuildingChoice>()
    enqueue { choices = catalogue() }.join()
    return choices
}

// The same, handed to `then` once read, so a sheet can open with it.
fun Session.withBuildingChoices(then: (List<BuildingChoice>) -> Unit) {
    enqueue { then(catalogue()) }
}

// The same, read in the queue.
internal suspend fun Session.catalogue(): List<BuildingChoice> = ask { it.buildingCatalogue() }.orEmpty()

// Copy the town with every building free of the deck, open the copy and
// pick the first building, as the iOS catalogue does. The original keeps
// its deck.
fun Session.copyWithUnlimitedBuildings() {
    if (loading || status == null) return
    // The open town is always the first slot. Only a load changes that.
    val original = slots.firstOrNull()?.id
    load(Source.Unlimited)
    enqueue {
        // The copy failed to open. The session shows why.
        if (slots.firstOrNull()?.id == original) return@enqueue
        val first = catalogue().firstOrNull() ?: return@enqueue
        buildings(BuildingTool.Mode.Place(first.model))
    }
}
