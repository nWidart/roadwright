package com.playroadwright.study

import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import kotlin.math.ceil

// Words in as many lines as they need, at most `room` wide.
internal fun lay(
    words: String, paint: TextPaint, room: Double, align: Layout.Alignment = Layout.Alignment.ALIGN_NORMAL,
): StaticLayout {
    val wide = minOf(room.toInt(), ceil(Layout.getDesiredWidth(words, paint)).toInt())
    return StaticLayout.Builder.obtain(words, 0, words.length, paint, wide).setAlignment(align).build()
}
