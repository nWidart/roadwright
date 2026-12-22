package com.playroadwright.game.feedback

import com.playroadwright.game.MapPaths
import com.playroadwright.game.Session
import com.playroadwright.game.map.Bounds
import com.playroadwright.game.map.Point
import uniffi.roadwright_native.GrownHomes
import uniffi.roadwright_native.ResidentMail
import uniffi.roadwright_native.Status

// Cues for what the town does by itself: a home that grew in view, a new
// letter and a thank-you. The first look at a town is not news. The session
// calls it with each new status. `view` is the part of the map on the
// screen, or null before the app has shown it.
class TownNews(private val session: Session, private val view: () -> Bounds?) : Session.Watcher {
    constructor(session: Session, feedback: GameFeedback) : this(session, {
        feedback.screen?.let { (width, height) ->
            session.map?.camera(session.camera, width, height)?.sees(width, height)
        }
    })

    private var homes: GrownHomes? = null
    // What Rust said about the status that is about to show.
    private var next: GrownHomes? = null
    private var writers = emptySet<String>()
    private var thanks = emptySet<Pair<ULong, String>>()

    init {
        session.watch(this)
    }

    override suspend fun showing(previous: Status?, status: Status, map: MapPaths?) {
        if (previous == null || previous.buildings != status.buildings) next = session.ask { it.grownHomes() }
    }

    override fun shown(previous: Status?, status: Status) {
        val first = previous == null
        hearHomes(first)
        status.mail?.let { read(it, first) }
    }

    private fun hearHomes(first: Boolean) {
        val now = next ?: return
        next = null
        val before = homes
        homes = now
        if (first || before == null || now.count <= before.count) return
        if (view()?.contains(Point(now.x.toDouble(), now.y.toDouble())) == true) session.cue(Cue.GROW)
    }

    private fun read(mail: ResidentMail, first: Boolean) {
        val open = mail.open.map { it.writer }.toSet()
        val hearts = mail.thanks.map { it.at to it.said }.toSet()
        if (!first) {
            if (!writers.containsAll(open)) session.cue(Cue.LETTER)
            if (!thanks.containsAll(hearts)) session.cue(Cue.THANKS)
        }
        writers = open
        thanks = hearts
    }
}
