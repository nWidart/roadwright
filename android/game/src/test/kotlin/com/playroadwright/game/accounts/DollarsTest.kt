package com.playroadwright.game.accounts

import java.util.Locale
import kotlin.test.Test
import kotlin.test.assertEquals
import uniffi.roadwright_native.Game

// ios/AccountsCheck.swift comes with the accounts. This is only the money
// that the bar at the top shows.
class DollarsTest {
    @Test
    fun `money has a sign, a dollar and groups of three`() {
        val before = Locale.getDefault()
        Locale.setDefault(Locale.US)
        try {
            assertEquals("$3,000", dollars(3000, signed = false))
            assertEquals("+$240", dollars(240))
            assertEquals("−$1,250", dollars(-1250))
            assertEquals("−$1,250", dollars(-1250, signed = false))
            assertEquals("$0", dollars(0))
            val status = Game(37u).advance(0u)
            assertEquals(dollars(status.budget, signed = false), status.budgetLabel)
            assertEquals("Free build", status.copy(freeBuild = true).budgetLabel)
            // A new language groups the digits its own way.
            Locale.setDefault(Locale.GERMANY)
            assertEquals("$3.000", dollars(3000, signed = false))
        } finally {
            Locale.setDefault(before)
        }
    }
}
