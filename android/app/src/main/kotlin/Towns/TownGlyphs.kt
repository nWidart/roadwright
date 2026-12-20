package com.playroadwright

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

// The glyphs of the menu, the town library and new games, in the box of
// 24 by 24 that every glyph uses.

// Part of a circle round (x, y), from `from` to `to` in degrees, clockwise
// on the screen from three o'clock.
internal fun arc(x: Float, y: Float, radius: Float, from: Float = 0f, to: Float = 360f): FloatArray {
    val steps = maxOf(4, (abs(to - from) / 15).toInt())
    return FloatArray(2 * (steps + 1)) {
        val angle = (from + (to - from) * (it / 2) / steps) * PI / 180
        if (it % 2 == 0) x + radius * cos(angle).toFloat() else y + radius * sin(angle).toFloat()
    }
}

private val menu = Glyph(floatArrayOf(4f, 6f, 20f, 6f), floatArrayOf(4f, 12f, 20f, 12f), floatArrayOf(4f, 18f, 20f, 18f))
private val folder = Glyph(floatArrayOf(3f, 19f, 3f, 5f, 9f, 5f, 11f, 8f, 21f, 8f, 21f, 19f, 3f, 19f))
private val gear = Glyph(
    arc(12f, 12f, 3f),
    *Array(8) {
        val angle = it * PI / 4
        floatArrayOf(
            12 + 5.5f * cos(angle).toFloat(), 12 + 5.5f * sin(angle).toFloat(),
            12 + 8.5f * cos(angle).toFloat(), 12 + 8.5f * sin(angle).toFloat())
    },
    arc(12f, 12f, 6f))
private val scope = Glyph(
    arc(12f, 12f, 7f), floatArrayOf(12f, 2f, 12f, 8f), floatArrayOf(12f, 16f, 12f, 22f),
    floatArrayOf(2f, 12f, 8f, 12f), floatArrayOf(16f, 12f, 22f, 12f))
private val chevron = Glyph(floatArrayOf(9f, 5f, 16f, 12f, 9f, 19f))
private val hammer = Glyph(
    floatArrayOf(5f, 20f, 14f, 11f), floatArrayOf(10f, 6f, 14f, 3f, 21f, 10f, 18f, 13f, 10f, 6f))
private val leave = Glyph(
    floatArrayOf(19f, 20f) + arc(13.5f, 11f, 5.5f, 0f, -180f) + floatArrayOf(8f, 16f), floatArrayOf(5f, 13f, 8f, 16f, 11f, 13f))
private val plus = Glyph(floatArrayOf(12f, 5f, 12f, 19f), floatArrayOf(5f, 12f, 19f, 12f))
private val receive = Glyph(
    floatArrayOf(12f, 3f, 12f, 14f), floatArrayOf(7f, 9f, 12f, 14f, 17f, 9f),
    floatArrayOf(4f, 14f, 4f, 20f, 20f, 20f, 20f, 14f))
private val send = Glyph(
    floatArrayOf(12f, 15f, 12f, 3f), floatArrayOf(7f, 8f, 12f, 3f, 17f, 8f),
    floatArrayOf(8f, 11f, 5f, 11f, 5f, 21f, 19f, 21f, 19f, 11f, 16f, 11f))
private val pencil = Glyph(floatArrayOf(4f, 20f, 5f, 15f, 16f, 4f, 20f, 8f, 9f, 19f, 4f, 20f), floatArrayOf(13f, 7f, 17f, 11f))
private val trash = Glyph(
    floatArrayOf(4f, 6f, 20f, 6f), floatArrayOf(9f, 6f, 9f, 3f, 15f, 3f, 15f, 6f),
    floatArrayOf(6f, 6f, 7f, 21f, 17f, 21f, 18f, 6f), floatArrayOf(10f, 10f, 10f, 17f), floatArrayOf(14f, 10f, 14f, 17f))
private val play = Glyph(floatArrayOf(7f, 4f, 19f, 12f, 7f, 20f, 7f, 4f))
private val tray = Glyph(
    floatArrayOf(12f, 3f, 12f, 13f), floatArrayOf(8f, 9f, 12f, 13f, 16f, 9f),
    floatArrayOf(3f, 13f, 8f, 13f, 9f, 16f, 15f, 16f, 16f, 13f, 21f, 13f, 21f, 20f, 3f, 20f, 3f, 13f))
private val savedTick = Glyph(arc(12f, 12f, 9f), floatArrayOf(8f, 12.5f, 11f, 15.5f, 16.5f, 9f))
private val copies = Glyph(
    floatArrayOf(8f, 7f, 8f, 3f, 20f, 3f, 20f, 17f, 16f, 17f), floatArrayOf(4f, 7f, 16f, 7f, 16f, 21f, 4f, 21f, 4f, 7f))
private val dice = Glyph(
    floatArrayOf(4f, 4f, 20f, 4f, 20f, 20f, 4f, 20f, 4f, 4f),
    arc(8.5f, 8.5f, 0.8f), arc(15.5f, 15.5f, 0.8f), arc(12f, 12f, 0.8f), arc(15.5f, 8.5f, 0.8f), arc(8.5f, 15.5f, 0.8f))
private val roll = Glyph(
    arc(12f, 12f, 7f, 200f, 340f), floatArrayOf(16f, 3f, 18.6f, 9.6f, 12f, 9f),
    arc(12f, 12f, 7f, 20f, 160f), floatArrayOf(8f, 21f, 5.4f, 14.4f, 12f, 15f))
private val house = Glyph(
    floatArrayOf(3f, 12f, 12f, 4f, 21f, 12f), floatArrayOf(6f, 10f, 6f, 20f, 18f, 20f, 18f, 10f),
    floatArrayOf(10f, 20f, 10f, 14f, 14f, 14f, 14f, 20f))
private val waves = Glyph(
    *Array(3) { row ->
        val y = 7f + 5 * row
        FloatArray(18) { if (it % 2 == 0) 3f + 2f * (it / 2) else y + if ((it / 2) % 2 == 0) 0f else -2f }
    })
private val truck = Glyph(
    floatArrayOf(2f, 6f, 14f, 6f, 14f, 17f, 2f, 17f, 2f, 6f), floatArrayOf(14f, 10f, 19f, 10f, 22f, 13f, 22f, 17f, 14f, 17f),
    arc(6f, 18f, 2f), arc(18f, 18f, 2f))
private val sunrise = Glyph(
    arc(12f, 17f, 5f, 180f, 360f), floatArrayOf(3f, 17f, 21f, 17f), floatArrayOf(5f, 21f, 19f, 21f),
    floatArrayOf(12f, 4f, 12f, 8f), floatArrayOf(4.5f, 9.5f, 7f, 12f), floatArrayOf(19.5f, 9.5f, 17f, 12f))
private val ring = Glyph(arc(12f, 12f, 9f))

// The Menu button of the play bar, and the rows of the menu.
val Glyph.Companion.MENU: Glyph get() = menu
val Glyph.Companion.FOLDER: Glyph get() = folder
val Glyph.Companion.GEAR: Glyph get() = gear
val Glyph.Companion.SCOPE: Glyph get() = scope
val Glyph.Companion.CHEVRON: Glyph get() = chevron

// Practice: an all-tools copy and the sandbox.
val Glyph.Companion.HAMMER: Glyph get() = hammer
val Glyph.Companion.LEAVE: Glyph get() = leave

// The town library.
val Glyph.Companion.PLUS: Glyph get() = plus
val Glyph.Companion.RECEIVE: Glyph get() = receive
val Glyph.Companion.SEND: Glyph get() = send
val Glyph.Companion.PENCIL: Glyph get() = pencil
val Glyph.Companion.TRASH: Glyph get() = trash
val Glyph.Companion.PLAY: Glyph get() = play
val Glyph.Companion.TRAY: Glyph get() = tray
val Glyph.Companion.SAVED: Glyph get() = savedTick
val Glyph.Companion.COPIES: Glyph get() = copies

// New game: the maps and scenarios.
val Glyph.Companion.DICE: Glyph get() = dice
val Glyph.Companion.ROLL: Glyph get() = roll
val Glyph.Companion.HOUSE: Glyph get() = house
val Glyph.Companion.WAVES: Glyph get() = waves
val Glyph.Companion.TRUCK: Glyph get() = truck
val Glyph.Companion.SUNRISE: Glyph get() = sunrise
val Glyph.Companion.RING: Glyph get() = ring
