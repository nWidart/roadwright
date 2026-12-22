package com.playroadwright.game.land

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.playroadwright.game.Session
import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.towns.Camera
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.LandOffer
import uniffi.roadwright_native.LandScout
import uniffi.roadwright_native.LandSite
import uniffi.roadwright_native.LandSwap
import uniffi.roadwright_native.Status

val LandScout.tile: LandTile get() = LandTile(x, y)

// Scouting the land around a town on a numbered map: the card of a tile,
// what the player does with it, and the site that shows on the map. Rust
// writes the words. Any other town buys its tiles with
// `Progress.unlockTile`. Use it from the session's thread.
class LandScouting internal constructor(private val session: Session) : Session.Watcher {
    // Whether tiles in this town can be scouted. Null until `open` has asked.
    var scouts by mutableStateOf<Boolean?>(null)
        private set

    var scout by mutableStateOf<LandScout?>(null)
        private set

    // A site that an earlier purchase opened, for a building that is still
    // in the deck.
    var guide by mutableStateOf<LandSite?>(null)
        private set

    // Why Rust refused the last action, or empty.
    var refusal by mutableStateOf("")
        private set

    // An action is under way, until the town is saved.
    var busy by mutableStateOf(false)
        private set

    // The tile that the last action opened. An exchange is an edit like a
    // road, so Undo takes it back while it is the last one.
    class Opened internal constructor(val tile: LandTile, val swapped: Boolean, internal val revision: UInt?)

    private var last by mutableStateOf<Opened?>(null)
    val opened: Opened? get() = last?.takeIf { it.revision == revision }

    // A site on the map, until the roads or the land change.
    private class Mark(val site: LandSite, val revision: UInt?)

    private var marked by mutableStateOf<Mark?>(null)
    val site: LandSite? get() = marked?.takeIf { it.revision == revision }?.site

    private val revision: UInt? get() = session.map?.snapshot?.revision

    // The land view is on screen, so its card has to keep up with the town.
    private var showing = false

    init {
        session.watch(this)
    }

    // The land view opened. The card of a tile stays when the player comes
    // back from a site on the map, or turned the phone (`again`). Without
    // one, show what the town needs first: a way to a site for a building
    // that has none, or the site it got.
    fun open(again: Boolean = false) {
        showing = true
        if (!again && marked == null) scout = null
        marked = null
        session.enqueue {
            if (scouts == null) scouts = session.ask { it.generatedPlay() }
            if (scouts == true && scout == null) read(null)
        }
    }

    // The land view closed, or a turn of the phone makes it again.
    fun close() {
        showing = false
        refusal = ""
    }

    // Scout a tile next to the town. The tile of the open card closes it.
    fun select(tile: LandTile) {
        if (busy) return
        refusal = ""
        last = null
        if (scout?.tile == tile) {
            scout = null
            return
        }
        session.cue(Cue.CHOOSE)
        session.enqueue { read(tile) }
    }

    // Spend a token on the scouted tile. A purchase that Rust warned about
    // may leave a building without a site, so ask for the way out. Each of
    // these takes the card that was on screen, so a late tap never acts on
    // another tile.
    fun buy(card: LandScout) = act(
        card,
        write = { it.buyTile(card.x, card.y, card.revision, card.level) },
        then = {
            last = Opened(card.tile, swapped = false, revision)
            if (card.warning != null) read(null) else scout = null
        })

    // Give back an empty outer tile for the scouted one.
    fun exchange(card: LandScout, swap: LandSwap) = act(
        card, undoable = true,
        write = { it.exchangeTile(swap.x, swap.y, card.x, card.y, card.revision, card.level) },
        then = {
            last = Opened(card.tile, swapped = true, revision)
            scout = null
            card.relief?.let { locate(it.site) }
        })

    // Undo the exchange that `opened` tells of, but no older edit: a second
    // tap may come before the town without the exchange shows.
    fun undoExchange() {
        val exchange = opened?.takeIf { it.swapped } ?: return
        if (busy || !session.canUndo) return
        busy = true
        session.undo { opened === exchange }
        session.enqueue { busy = false }
    }

    // Take what Rust offers a town whose tokens cannot reach a site.
    fun advance(card: LandScout) = act(
        card,
        write = { it.advanceLand(card.x, card.y, card.revision, card.level) },
        then = {
            scout = null
            card.relief?.let { locate(it.site) }
        })

    // Show a site on the map, a little above the middle, so that the card
    // under it leaves its name in sight.
    fun locate(site: LandSite) {
        marked = Mark(site, revision)
        val zoom = maxOf(NEAR, session.camera?.zoom ?: 0.0)
        session.camera = Camera(site.x.toDouble(), site.y + ABOVE / zoom, zoom)
    }

    fun hideSite() {
        marked = null
    }

    private class Refused(reason: String) : Exception(reason)

    // Do one thing with the scouted tile of `card`. `write` answers why Rust
    // refused it, or an empty text. A refusal shows on the card, not as an
    // alert: the card that shows it is a fresh one.
    private fun act(
        card: LandScout, undoable: Boolean = false, write: (Game) -> String, then: suspend () -> Unit,
    ) {
        if (busy || scout?.tile != card.tile || session.loading || session.tool != null) return
        busy = true
        refusal = ""
        last = null
        session.enqueue {
            var took = false
            try {
                // Another tile was on its way, or another town, which has
                // no card.
                if (scout?.tile != card.tile) return@enqueue
                val change = { game: Game ->
                    val reason = write(game)
                    if (reason.isNotEmpty()) throw Refused(reason)
                    true
                }
                if (undoable) session.commit(change = change) else session.change(change)
                took = true
                then()
            } catch (refused: Refused) {
                refusal = refused.message.orEmpty()
                session.cue(Cue.REFUSED)
                read(card.tile)
            } finally {
                // After the save that the change queued.
                session.enqueue {
                    busy = false
                    if (took && session.saved) session.cue(Cue.UNLOCK)
                }
            }
        }
    }

    // Read the card of a tile, or with no tile the one the town needs
    // first. Call it in the queue.
    private suspend fun read(tile: LandTile?) {
        val (offer, card) = session.ask { game ->
            val offer = game.landOffer()
            val relief = (offer as? LandOffer.Relief)?.scout
            offer to if (relief != null && (tile == null || tile == relief.tile)) relief else tile?.let { game.scoutTile(it.x, it.y) }
        } ?: return
        guide = (offer as? LandOffer.Site)?.site
        scout = card
    }

    override fun shown(previous: Status?, status: Status) {
        if (previous == null) {
            scouts = null
            scout = null
            guide = null
            refusal = ""
            last = null
            marked = null
            if (showing) open(again = true)
            return
        }
        if (marked != null && site == null) marked = null
        val card = scout ?: return
        // An action reads the land again itself.
        if (busy || (card.revision == revision && card.level == status.level)) return
        if (showing) session.enqueue { read(card.tile) } else scout = null
    }

    private companion object {
        // The scale that shows a site with its street, in points a metre.
        const val NEAR = 1.5

        // How far above the middle a site shows, in points.
        const val ABOVE = 60.0
    }
}
