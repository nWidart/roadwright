package com.playroadwright.cloud

import com.playroadwright.shared.Glyph
import com.playroadwright.towns.arc

// The glyphs of cloud saves, in the box of 24 by 24 that every glyph uses.

// A cloud, lower than the box so a small mark fits inside.
private val outline = arc(7.5f, 15f, 3.5f, 90f, 250f) + arc(12.5f, 11.5f, 5f, 200f, 330f) +
    arc(17.5f, 15f, 3.5f, 270f, 450f) + floatArrayOf(7.5f, 18.5f)
private val cloud = Glyph(outline)
private val cloudDown = Glyph(outline, floatArrayOf(12f, 10.5f, 12f, 16f), floatArrayOf(9.5f, 13.5f, 12f, 16f, 14.5f, 13.5f))
private val cloudUp = Glyph(outline, floatArrayOf(12f, 16.5f, 12f, 11f), floatArrayOf(9.5f, 13.5f, 12f, 11f, 14.5f, 13.5f))
private val cloudTick = Glyph(outline, floatArrayOf(9f, 14f, 11.2f, 16.2f, 15.5f, 11.5f))
private val drive = Glyph(
    floatArrayOf(3f, 8f, 21f, 8f, 21f, 17f, 3f, 17f, 3f, 8f), floatArrayOf(3f, 13f, 21f, 13f),
    arc(17f, 15f, 0.6f))
private val lock = Glyph(floatArrayOf(5.5f, 11f, 18.5f, 11f, 18.5f, 21f, 5.5f, 21f, 5.5f, 11f), arc(12f, 11f, 4f, 180f, 360f))
private val person = Glyph(arc(12f, 8f, 3.5f), arc(12f, 21f, 7f, 180f, 360f))
private val people = Glyph(
    arc(9f, 9f, 3f), arc(9f, 20f, 6f, 180f, 360f),
    arc(16.5f, 8f, 2.5f), arc(16.5f, 17f, 5f, 230f, 360f))
private val refresh = Glyph(arc(12f, 12f, 7.5f, 300f, 600f), floatArrayOf(4.8f, 5.2f, 8.25f, 5.5f, 6.8f, 8.7f))

val Glyph.Companion.CLOUD: Glyph get() = cloud
val Glyph.Companion.CLOUD_DOWNLOAD: Glyph get() = cloudDown
val Glyph.Companion.CLOUD_UPLOAD: Glyph get() = cloudUp
val Glyph.Companion.CLOUD_SAVED: Glyph get() = cloudTick
val Glyph.Companion.CLOUD_DEVICE: Glyph get() = drive
val Glyph.Companion.CLOUD_LOCK: Glyph get() = lock
val Glyph.Companion.CLOUD_ACCOUNT: Glyph get() = person
val Glyph.Companion.CLOUD_PEOPLE: Glyph get() = people
val Glyph.Companion.CLOUD_SYNC: Glyph get() = refresh
