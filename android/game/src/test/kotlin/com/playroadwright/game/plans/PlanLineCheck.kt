package com.playroadwright.game.plans

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals

// The heights of a road preview, as map/decks.ts of the web has them.
class PlanLineCheck {
    @Test
    fun aRampIsDrawnOverTheGroundAllTheWayUp() {
        val heights = listOf(0f, 0.01f, 0.02f, 0.6f, 1.4f, 1.6f, 9f)
        assertEquals(listOf(0, 0, 1, 1, 1, 2, 2), heights.map(PlanLine::level))
        val ramp = PlanLine.of(listOf(0f, 0f, 200f, 0f), listOf(0f, 2f))
        assertEquals(0..2, ramp.levels)
        val parts = (0..2).map { ramp.stretches(it).single().flat() }
        assertEquals(2f, parts[0][2], 0.01f)
        assertEquals(150f, parts[1][2], 0.01f)
        // The parts meet.
        assertEquals(parts[1][2], parts[2][0])
        val runs = ramp.runs()
        assertEquals(20, runs.size)
        assertEquals(1.9f, runs.last().height, 0.001f)
    }

    @Test
    fun aRoadThatLeavesALevelAndComesBackHasTwoPartsThere() {
        val bridge = PlanLine.of(listOf(0f, 0f, 50f, 0f, 100f, 0f), listOf(1f, 2f, 1f))
        assertEquals(2, bridge.stretches(1).size)
        assertEquals(1, bridge.stretches(2).size)
        assertEquals(0, bridge.stretches(0).size)
    }

    @Test
    fun twoPointsInOnePlaceCountOnce() {
        assertEquals(2, PlanLine.of(listOf(0f, 0f, 0f, 0f, 10f, 0f), listOf(0f, 0f, 0f)).count)
        assertEquals(0, PlanLine.of(emptyList(), emptyList()).count)
        assertEquals(0..0, PlanLine.of(emptyList(), emptyList()).levels)
    }

    // Plus is to the right on a map where y grows downwards.
    @Test
    fun aCornerKeepsItsDistanceFromBothSides() {
        val line = PlanLine.of(listOf(0f, 0f, 10f, 0f, 10f, 10f), emptyList(), shift = 2f)
        assertContentEquals(floatArrayOf(0f, 2f, 8f, 2f, 8f, 10f), line.flat())
    }

    @Test
    fun aShadowFallsFurtherFromAHigherRoad() {
        val line = PlanLine.of(listOf(0f, 0f, 10f, 0f), listOf(0f, 1f))
        assertContentEquals(floatArrayOf(0f, 0f, 12.6f, 2.6f), line.shadow())
    }

    @Test
    fun aWalkGoesRoundACorner() {
        val steps = mutableListOf<Float>()
        PlanLine.of(listOf(0f, 0f, 30f, 0f, 30f, 30f), emptyList()).walk(8f, 24f) { x, y, _, _, _ -> steps += x + y }
        assertEquals(listOf(8f, 32f, 56f), steps)
    }
}
