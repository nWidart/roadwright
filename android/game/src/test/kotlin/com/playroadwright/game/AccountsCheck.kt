package com.playroadwright.game

import com.playroadwright.game.accounts.AccountScale
import com.playroadwright.game.accounts.Accounts
import com.playroadwright.game.accounts.TownBooks
import com.playroadwright.game.accounts.dollars
import com.playroadwright.game.accounts.upkeepNote
import com.playroadwright.game.inspection.Inspection
import com.playroadwright.game.progression.Progress
import java.text.NumberFormat
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import uniffi.roadwright_native.DayNotes
import uniffi.roadwright_native.Game

// Ports ios/AccountsCheck.swift.
class AccountsCheck {
    @Test
    fun checkAccounts() = checking {
        val mixed = AccountScale(listOf(-30, 0, 60))
        assertTrue(mixed.zero == 36.0 && mixed.length(-30) == 18.0 && mixed.length(60) == 36.0)
        assertTrue(AccountScale(listOf(0)).zero == 27.0 && AccountScale(listOf(0)).length(0) == 0.0)
        assertTrue(AccountScale(listOf(-35, -20)).zero == 0.0 && AccountScale(listOf(10, 25)).zero == 54.0)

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
        assertTrue(!opening.free && opening.unfunded == 0)

        assertTrue(game.buildBridge())
        val spent = Accounts.read(game)
        assertTrue(spent.today.roads == 240 && spent.todayNet == -240 && spent.cash == 2760)
        assertEquals(5, spent.forecast.assessment.maintenance)
        val assessment = spent.forecast.assessment
        val fixed = 80 + assessment.residential + assessment.commercial - 5
        assertEquals((2760 + 7 * fixed).toDouble(), game.financeNotes().week)
        assertTrue(game.undo())
        val undone = Accounts.read(game)
        assertTrue(undone.todayNet == 0 && undone.cash == opening.cash)
        assertTrue(game.redo())
        game.advance(1801u)
        val settled = Accounts.read(game)
        val first = settled.days[0]
        assertTrue(first.day == 1 && !first.free && first.activity.roads == 240)
        assertTrue(first.activity.deliveries == 9 && first.workers == 12)
        assertTrue(first.operating == 105 && first.net == -135)
        assertTrue(settled.cash - opening.cash == first.net && settled.todayNet == 0)
        assertTrue(settled.forecast.samples == 0 && settled.previous == null)

        game.advance((7 * 2400).toUShort())
        store.save(town)
        val session = session(store)
        val progress = Progress(session, Inspection(session))
        session.load(Source.Resume)
        val books = progress.books()
        val report = books.accounts
        assertEquals((2..8).toList(), report.days.map { it.day })
        assertTrue(report.forecast.samples == 7 && report.cash == session.status!!.budget)
        assertTrue(report.days.any { it.activity.grants > 0 && it.net > it.operating })
        for (day in report.days) {
            assertEquals(day.operating, books.operating(day).sumOf { it.amount })
            assertEquals(day.net, day.operating + books.other(day).sumOf { it.amount })
            assertEquals("Day ${day.day}", books.notes(day)?.title)
        }
        assertEquals(game.progression().lastDay!!.day.toInt(), report.days.last().day)
        assertFalse(report.free)
        assertNull(session.error)
    }

    // A made-up town tells fares from funding and level grants from
    // letters. The others keep the shorter list, as on the web.
    @Test
    fun `the rows of a day are those of the web`() {
        val accounts = Accounts.read(Game.generated(7u))
        val activity = Accounts.Activity(
            deliveries = 3, letters = 150, grants = 100, fares = 6, funding = 9, costs = 60, purchases = 800,
            roads = -20)
        val day = Accounts.Statement(
            day = 2, free = false, activity = activity, assessment = Accounts.Assessment(4, 5, 6), base = 80,
            workers = 12, toll = 1, relief = 7, operating = 54, net = -469)
        val notes = Game.generated(7u).financeNotes()
        val made = TownBooks(accounts, notes, generated = true)
        assertEquals(
            listOf(
                "Daily grant" to 80, "On-time workers" to 12, "Residential tax" to 4, "Commercial tax" to 5,
                "Deliveries and tolls" to 4, "Bus fares" to 6, "Transit funding" to 9, "Bus service" to -60,
                "Road upkeep" to -6),
            made.operating(day).map { it.title to it.amount })
        assertEquals(
            listOf(
                "Level grants" to 100, "Letters" to 150, "Roads after refunds" to 20, "Bus purchases" to -800,
                "Repair relief" to 7),
            made.other(day).map { it.title to it.amount })
        val classic = TownBooks(accounts, notes, generated = false)
        assertTrue(classic.operating(day).any { it.title == "Fares and transit funding" && it.amount == 15 })
        assertTrue(classic.other(day.copy(relief = 0)).map { it.title } ==
            listOf("Levels and letters", "Roads after refunds", "Bus purchases"))
        assertEquals(activity.run { deliveries + letters + grants + fares + funding - costs - purchases - roads },
            made.activity(activity).sumOf { it.amount })
    }

    // The first day has no statement yet. The web then shows fares with
    // funding and level grants with letters in every town, and in a made-up
    // town tells them apart from the next day on.
    @Test
    fun `the first day has the short rows of the web`() {
        val activity = Accounts.Activity(
            deliveries = 3, letters = 150, grants = 100, fares = 6, funding = 9, costs = 60, purchases = 800,
            roads = -20)
        val accounts = Accounts.read(Game.generated(7u)).copy(today = activity)
        assertTrue(accounts.days.isEmpty())
        val notes = Game.generated(7u).financeNotes()
        val short = listOf(
            "Deliveries" to 3, "Fares and transit funding" to 15, "Bus service" to -60, "Levels and letters" to 250,
            "Roads after refunds" to 20, "Bus purchases" to -800)
        for (generated in listOf(true, false)) {
            assertEquals(short, TownBooks(accounts, notes, generated).today().map { it.title to it.amount })
        }
        val day = Accounts.Statement(1, false, activity, Accounts.Assessment(0, 0, 0), 0, 0, 0, 0, 0, 0)
        val later = accounts.copy(days = listOf(day))
        assertEquals(short, TownBooks(later, notes, generated = false).today().map { it.title to it.amount })
        assertEquals(
            listOf(
                "Deliveries", "Bus fares", "Transit funding", "Bus service", "Level grants", "Letters",
                "Roads after refunds", "Bus purchases"),
            TownBooks(later, notes, generated = true).today().map { it.title })
    }

    // The words of a day come with it. The warning follows the day on show.
    @Test
    fun `each day has its own words`() {
        val days = listOf(2, 3).map {
            DayNotes(it.toUInt(), "Day $it", attendance = "", comparison = "", warning = "Warning $it")
        }
        val notes = Game.generated(7u).financeNotes().copy(warning = "No day yet", days = days)
        val books = TownBooks(Accounts.read(Game.generated(7u)), notes, generated = true)
        val zero = Accounts.Assessment(0, 0, 0)
        val none = Accounts.Activity(0, 0, 0, 0, 0, 0, 0, 0)
        fun day(day: Int) = Accounts.Statement(day, false, none, zero, 0, 0, 0, 0, 0, 0)
        assertEquals("No day yet", books.warning(null))
        assertEquals("Warning 3", books.warning(day(3)))
        assertEquals("Day 2", books.notes(day(2))?.title)
        assertNull(books.notes(day(9)))
    }

    @Test
    fun `an edit says what it adds to the upkeep`() {
        assertEquals(" · +$3/day upkeep", upkeepNote(3))
        assertEquals(" · −$3/day upkeep", upkeepNote(-3))
        assertEquals("", upkeepNote(0))
    }
}
