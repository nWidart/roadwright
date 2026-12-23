package com.playroadwright.game.buildings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.map.Point
import com.playroadwright.game.overlays.MapLayer
import kotlin.coroutines.cancellation.CancellationException
import uniffi.roadwright_native.BuildingChoice
import uniffi.roadwright_native.BuildingSite
import uniffi.roadwright_native.BuildingTarget
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.PlacingReach
import uniffi.roadwright_native.Status

// What the building catalogue shows of each model. Ported from the iOS
// BuildingTool.swift.

// A model with no cards left in the deck stays on the map but cannot be
// placed.
val BuildingChoice.available: Boolean get() = remaining != 0u

val BuildingChoice.shortName: String
    get() = name.replace(" residential", " home").replace(" commercial", " shop")

// Shops have two capacities. Producers show terrain and workers, or
// workers and the recipe. TalkBack reads the full facts.
val BuildingChoice.summary: String
    get() = facts.split(" · ").take(if (kind == 1u || kind == 3u) 2 else 1).joinToString("\n")

// Let the magnifier leave a clear view from the finger to each building
// that would spoil the site. `screen` turns metres into points.
fun BuildingSite.sourceLines(finger: Point, screen: (Point) -> Point): List<List<Point>> =
    sources.filter { it.active }.map { listOf(finger, screen(Point(it.x.toDouble(), it.y.toDouble()))) }

// How far the building could reach, for thin circles round its plot. An open
// noise or air layer leaves out the other one.
fun BuildingSite.limits(open: MapLayer?): List<PlacingReach> = placing?.reach.orEmpty().filter {
    when (open) {
        MapLayer.NOISE -> it.noise
        MapLayer.AIR -> !it.noise
        else -> true
    }
}

// The building catalogue of the open town: every model, and how many
// cards of each the deck has left. The session keeps one, which the
// building tool, the catalogue and the town's progress all read. It is
// read where iOS reads it: on a load, after an edit, Undo or Redo, and
// when a step changes the people or the level, before that step shows.
class BuildingDeck internal constructor(private val session: Session) : Session.Watcher {
    var choices by mutableStateOf(emptyList<BuildingChoice>())
        private set

    // A town with limited buildings has missions. One with unlimited
    // buildings has none.
    val limited: Boolean get() = choices.firstOrNull()?.remaining != null

    // What removing this building does, for the building tool and the
    // bulldozer.
    fun removalHint(selected: BuildingTarget): String {
        val choice = choices.getOrNull(selected.plot.model.toInt())
        val consequence = if (choice?.kind == 0u) "Residents will leave town." else "Workers will lose their jobs."
        return "Remove ${choice?.name?.lowercase() ?: "this building"}? Free. $consequence"
    }

    // How the deck is read. A check swaps it to make the read fail.
    internal var read: (Game) -> List<BuildingChoice> = { it.buildingCatalogue() }

    // What the steps under way did to the deck: whether they changed it,
    // and the deck read for them, or null when the read failed.
    private class Stepped(val changed: Boolean, val choices: List<BuildingChoice>?)

    private var stepped: Stepped? = null

    // Counts the towns opened, so that a read queued for one town never
    // lands on the next.
    private var opened = 0

    init {
        session.watch(this)
    }

    // A failed read keeps the deck that showed and lets the step show.
    override suspend fun stepping(from: Status, to: Status) {
        val changed = from.people != to.people || to.level > from.level
        stepped = Stepped(changed, if (changed) attempt() else null)
    }

    override fun shown(previous: Status?, status: Status) {
        val step = stepped
        stepped = null
        if (previous == null) opened += 1
        when {
            step?.choices != null -> choices = step.choices
            // A load, an edit, Undo or Redo, or a read that failed.
            step == null || step.changed -> later()
        }
    }

    // Read the deck after the new status shows, in the queue, so that
    // showing it never waits for the read. A town opened since drops it.
    private fun later() {
        val town = opened
        session.enqueue { if (town == opened) attempt()?.let { choices = it } }
    }

    // The deck, or null when the read failed. Never the end of the session.
    private suspend fun attempt(): List<BuildingChoice>? = try {
        session.ask(read).orEmpty()
    } catch (closing: CancellationException) {
        throw closing
    } catch (_: Exception) {
        null
    }
}

// Run `then` once the deck is read, so a sheet can open with it.
fun Session.whenDeckRead(then: () -> Unit) {
    enqueue { then() }
}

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
        // The deck reads the copy only after this, so read it here.
        val first = ask(deck.read)?.firstOrNull() ?: return@enqueue
        buildings(BuildingTool.Mode.Place(first.model))
    }
}
