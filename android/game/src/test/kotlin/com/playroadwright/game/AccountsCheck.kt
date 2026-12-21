package com.playroadwright.game

import com.playroadwright.game.accounts.AccountScale
import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.expenses
import com.playroadwright.game.accounts.income
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.progression.Progress
import java.text.NumberFormat
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

// Ports ios/AccountsCheck.swift.
class AccountsCheck {
    @Test
    fun checkAccounts() = checking {
        val mixed = AccountScale(listOf(-30, 0, 60))
        assertTrue(mixed.zero == 36.0 && mixed.length(-30) == 18.0 && mixed.length(60) == 36.0)
        assertTrue(AccountScale(listOf(0)).zero == 27.0 && AccountScale(listOf(0)).length(0) == 0.0)
        assertTrue(AccountScale(listOf(-35, -20)).zero == 0.0 && AccountScale(listOf(10, 25)).zero == 54.0)

        val refund = Accounts.Activity(
            deliveries = 3, letters = 150, grants = 100, fares = 6,
            funding = 9, costs = 60, purchases = 800, roads = -20)
        val entries = refund.entries
        assertTrue(entries.income == 288 && entries.expenses == 860)
        assertEquals("−$" + NumberFormat.getNumberInstance().format(2.5), dollars(-2.5))
        assertTrue(dollars(0) == "$0" && dollars(5) == "+$5")
        val store = store("accounts")
        val town = store.add(river)
        val game = town.game
        val before = game.save()
        val opening = Accounts.read(game)
        assertContentEquals(before, game.save())
        assertTrue(opening.cash == 3000 && opening.days.isEmpty() && opening.previous == null)
        assertTrue(opening.todayNet == 0 && opening.forecast.samples == 0)
        assertEquals("Pending", opening.forecast.variable(0))
        assertTrue(!opening.free && opening.unfunded == 0)

        assertTrue(game.buildBridge())
        val spent = Accounts.read(game)
        assertTrue(spent.today.roads == 240 && spent.todayNet == -240 && spent.cash == 2760)
        assertEquals(5, spent.forecast.assessment.maintenance)
        val assessment = spent.forecast.assessment
        val fixed = 80 + assessment.residential + assessment.commercial - 5
        assertEquals((2760 + 7 * fixed).toDouble(), spent.week)
        assertTrue(game.undo())
        val undone = Accounts.read(game)
        assertTrue(undone.todayNet == 0 && undone.cash == opening.cash)
        assertTrue(game.redo())
        game.advance(1801u)
        val settled = Accounts.read(game)
        val first = settled.days[0]
        assertTrue(first.day == 1 && !first.free && first.activity.roads == 240)
        assertTrue(first.activity.deliveries == 9 && first.workers == 12)
        assertTrue(first.entries.income == 110 && first.entries.expenses == 245)
        assertTrue(first.operating == 105 && first.net == -135)
        assertTrue(settled.cash - opening.cash == first.net && settled.todayNet == 0)
        assertTrue(settled.forecast.samples == 0 && settled.previous == null)

        game.advance((7 * 2400).toUShort())
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        val report = progress.accounts()
        assertEquals((2..8).toList(), report.days.map { it.day })
        assertTrue(report.forecast.samples == 7 && report.cash == session.status!!.budget)
        assertEquals("$0", report.forecast.variable(0))
        assertEquals("+$2", report.forecast.variable(2))
        assertTrue(report.days.any { it.activity.grants > 0 && it.net > it.operating })
        for (day in report.days) {
            assertEquals(day.net, day.entries.income - day.entries.expenses)
        }
        assertEquals(game.progression().lastDay!!.day.toInt(), report.days.last().day)
        assertFalse(report.free)
        assertNull(session.error)
    }
}
