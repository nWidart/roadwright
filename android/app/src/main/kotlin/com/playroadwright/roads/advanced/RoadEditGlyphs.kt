package com.playroadwright.roads.advanced

import com.playroadwright.shared.Glyph
import com.playroadwright.shared.ring

// The glyphs of the road edits: the catalogue's Tools tab, its cards and
// the road card's actions.
private val roadTools = Glyph(
    floatArrayOf(4f, 20f, 13f, 11f),
    floatArrayOf(13f, 11f, 12f, 7f, 15f, 4f, 19f, 3.5f, 16.5f, 6.5f, 17.5f, 7.5f, 20.5f, 5f, 20f, 9f, 17f, 12f, 13f, 11f),
    floatArrayOf(14f, 15f, 19f, 20f), floatArrayOf(4f, 4f, 7f, 4f, 11f, 8f))
private val paintLane = Glyph(
    floatArrayOf(4f, 20f, 11f, 13f),
    floatArrayOf(11f, 13f, 16f, 8f, 20f, 12f, 15f, 17f, 11f, 13f), floatArrayOf(13f, 11f, 17f, 15f))
private val addLane = Glyph(
    floatArrayOf(4f, 3f, 4f, 21f), floatArrayOf(13f, 3f, 13f, 21f),
    floatArrayOf(8.5f, 4f, 8.5f, 7f), floatArrayOf(8.5f, 10.5f, 8.5f, 13.5f), floatArrayOf(8.5f, 17f, 8.5f, 20f),
    floatArrayOf(16f, 12f, 22f, 12f), floatArrayOf(19f, 9f, 19f, 15f))
private val removeLane = Glyph(ring(12f, 12f, 9f), floatArrayOf(7.5f, 12f, 16.5f, 12f))
private val busLane = Glyph(
    floatArrayOf(5f, 18f, 5f, 5f, 7f, 3f, 17f, 3f, 19f, 5f, 19f, 18f, 5f, 18f),
    floatArrayOf(5f, 11f, 19f, 11f), floatArrayOf(8f, 18f, 8f, 21f), floatArrayOf(16f, 18f, 16f, 21f),
    floatArrayOf(8f, 14.5f, 9f, 14.5f), floatArrayOf(15f, 14.5f, 16f, 14.5f))
private val smallBrush = Glyph(
    floatArrayOf(4f, 15f, 12f, 7f, 18f, 13f, 10f, 21f, 4f, 15f), floatArrayOf(8f, 11f, 14f, 17f),
    floatArrayOf(10f, 21f, 21f, 21f))
private val largeBrush = Glyph(
    floatArrayOf(3f, 14f, 12f, 5f, 20f, 13f, 11f, 22f, 3f, 14f), floatArrayOf(6f, 11f, 14f, 19f),
    floatArrayOf(8f, 9f, 16f, 17f))
private val clearTraffic = Glyph(
    floatArrayOf(3f, 15f, 3f, 11f, 7f, 11f, 10f, 7f, 16f, 7f, 19f, 11f, 21f, 11f, 21f, 15f),
    floatArrayOf(9.5f, 15f, 14.5f, 15f), ring(7f, 16f, 2.5f), ring(17f, 16f, 2.5f))
private val upgrade = Glyph(ring(12f, 12f, 9f), floatArrayOf(12f, 17f, 12f, 7f), floatArrayOf(8f, 11f, 12f, 7f, 16f, 11f))
private val reshape = Glyph(
    floatArrayOf(4f, 20f, 5f, 15f, 8f, 11f, 12f, 10f, 16f, 9f, 19f, 6f, 20f, 4f),
    ring(4f, 20f, 1.5f), ring(20f, 4f, 1.5f))

// The Tools tab of the road catalogue.
val Glyph.Companion.ROAD_TOOLS: Glyph get() = roadTools

// Paint bus lane.
val Glyph.Companion.PAINT_LANE: Glyph get() = paintLane

// Add lane.
val Glyph.Companion.ADD_LANE: Glyph get() = addLane

// Remove lane.
val Glyph.Companion.REMOVE_LANE: Glyph get() = removeLane

// Add bus lane.
val Glyph.Companion.BUS_LANE: Glyph get() = busLane

// The small and the large brush, which cut roads.
val Glyph.Companion.SMALL_BRUSH: Glyph get() = smallBrush
val Glyph.Companion.LARGE_BRUSH: Glyph get() = largeBrush

// Clear traffic.
val Glyph.Companion.CLEAR_TRAFFIC: Glyph get() = clearTraffic

// Upgrade and Reshape on the road card.
val Glyph.Companion.UPGRADE_ROAD: Glyph get() = upgrade
val Glyph.Companion.RESHAPE_ROAD: Glyph get() = reshape
