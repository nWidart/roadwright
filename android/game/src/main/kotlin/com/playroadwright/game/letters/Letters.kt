package com.playroadwright.game.letters

import com.playroadwright.game.feedback.Cue
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.map.Point
import com.playroadwright.game.playback.Moment
import com.playroadwright.game.playback.Playback
import com.playroadwright.game.towns.Camera
import kotlin.math.abs
import kotlin.time.Duration.Companion.milliseconds
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.LetterThanks
import uniffi.roadwright_native.ResidentLetter
import uniffi.roadwright_native.ResidentMail

val ResidentLetter.pin: Point get() = Point(x.toDouble(), y.toDouble())
val ResidentLetter.home: Point get() = Point(homeX.toDouble(), homeY.toDouble())

val ResidentLetter.guidance: String
    get() = when {
        help.isNotEmpty() -> help
        !hasStretch -> "The usual route is broken. The pin marks home for now."
        else -> pinNote
    }

val LetterThanks.home: Point get() = Point(homeX.toDouble(), homeY.toDouble())

// A pin on the map: an open letter or a thank-you.
sealed interface LetterMark {
    val point: Point

    data class Envelope(val letter: ResidentLetter) : LetterMark {
        override val point get() = letter.pin
    }

    data class Heart(val heart: LetterThanks) : LetterMark {
        override val point get() = heart.home
    }

    // Where the tip of the pin is on the screen, in points.
    fun tip(camera: Camera, center: Point) =
        Point(center.x + (point.x - camera.x) * camera.zoom, center.y + (point.y - camera.y) * camera.zoom)
}

data class Letters(
    val open: List<ResidentLetter> = emptyList(),
    val thanks: List<LetterThanks> = emptyList(),
    // Keep the payout visible briefly, even if the player pauses.
    val fresh: Map<ULong, Moment> = emptyMap(),
    val lastWriter: String? = null,
    val reading: LetterThanks? = null,
) {
    // `since` is the tick of the last status, or null for a town that
    // has just opened.
    fun receive(mail: ResidentMail, since: ULong?, now: Moment = Playback.now()): Letters {
        val start = if (since == null) Letters() else this
        val keep = start.reading?.takeIf { reading ->
            mail.thanks.any { it.at == reading.at && it.said == reading.said }
        }
        val fresh = start.fresh.filterValues { it > now }.toMutableMap()
        if (since != null) {
            for (heart in mail.thanks) if (heart.at > since && heart.paid > 0u) fresh[heart.at] = now + 3200.milliseconds
        }
        return start.copy(open = mail.open, thanks = mail.thanks, fresh = fresh, reading = keep)
    }

    val next: ResidentLetter?
        get() {
            val i = open.indexOfFirst { it.writer == lastWriter }
            return if (i < 0) open.firstOrNull() else open[(i + 1) % open.size]
        }

    val marks: List<LetterMark> get() = open.map(LetterMark::Envelope) + thanks.map(LetterMark::Heart)

    // The pin under a tap with no tool open, the top one first. A pin takes
    // taps over a finger-sized area in points, at any zoom.
    fun hit(tap: Point, camera: Camera, center: Point): LetterMark? = marks.lastOrNull { mark ->
        val tip = mark.tip(camera, center)
        abs(tap.x - tip.x) <= 22 && tap.y >= tip.y - 44 && tap.y <= tip.y + 2
    }
}

fun Inspection.receiveLetters(mail: ResidentMail, since: ULong?) {
    letters = letters.receive(mail, since)
    val writer = inspector.letterWriter ?: return
    if (mail.open.none { it.writer == writer }) dismiss()
}

val Inspection.selectedLetter: ResidentLetter?
    get() {
        val writer = inspector.detail?.frame?.writer ?: return null
        return letters.open.firstOrNull { it.writer == writer }
    }

// That letter, if the card opened from its pin. The card is about the letter
// then, and not about its writer.
val Inspection.pickedLetter: ResidentLetter? get() = selectedLetter?.takeIf { it.writer == inspector.letterWriter }

fun Inspection.nextLetter() {
    letters.next?.let { readMark(LetterMark.Envelope(it)) }
}

fun Inspection.readMark(mark: LetterMark) {
    if (session.loading || session.tool != null) return
    focus(mark.point)
    when (mark) {
        is LetterMark.Envelope -> {
            inspect(InspectionRequest.Entity(mark.letter.writer))
            inspector = inspector.copy(letterWriter = mark.letter.writer)
        }
        is LetterMark.Heart -> {
            dismiss()
            letters = letters.copy(reading = mark.heart)
            session.cue(Cue.LOOK)
        }
    }
}

fun Inspection.showLetterHome(letter: ResidentLetter) {
    focus(letter.home)
    inspect(InspectionRequest.Map(letter.homeX, letter.homeY, 1f))
    inspector = inspector.copy(expanded = true, people = true)
}
