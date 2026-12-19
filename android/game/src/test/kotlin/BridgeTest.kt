package com.playroadwright.game

import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.restore

class BridgeTest {
    @Test
    fun `a restored game plays the same next step`() {
        val game = Game(37u)
        val status = game.advance(100u)
        val copy = assertNotNull(restore(game.save()))
        assertEquals(status.tick + 1u, copy.advance(1u).tick)
        game.advance(1u)
        assertContentEquals(game.save(), copy.save())
    }
}
