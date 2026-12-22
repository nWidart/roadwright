package com.playroadwright.game.accounts

import uniffi.roadwright_native.DayNotes
import uniffi.roadwright_native.FinanceNotes
import uniffi.roadwright_native.Game

// The accounts with the words that go with them, read at one moment.
data class TownBooks(val accounts: Accounts, val notes: FinanceNotes, private val generated: Boolean) {
    fun notes(day: Accounts.Statement): DayNotes? = notes.days.firstOrNull { it.day.toInt() == day.day }

    // What keeps the balance low, for the day on show.
    fun warning(day: Accounts.Statement?): String = day?.let(::notes)?.warning ?: notes.warning

    // The rows of a day in the order and the words of the web's City
    // finances. A made-up town tells fares from funding, and level grants
    // from letters.
    fun operating(day: Accounts.Statement): List<AccountEntry> {
        val a = day.activity
        return listOf(
            AccountEntry("Daily grant", day.base),
            AccountEntry("On-time workers", day.workers, notes(day)?.attendance.orEmpty()),
            AccountEntry("Residential tax", day.assessment.residential),
            AccountEntry("Commercial tax", day.assessment.commercial),
            AccountEntry("Deliveries and tolls", a.deliveries + day.toll),
        ) + transit(a) + listOf(
            AccountEntry("Bus service", -a.costs),
            AccountEntry("Road upkeep", -day.assessment.maintenance),
        )
    }

    // What changed the cash beside the operating result.
    fun other(day: Accounts.Statement): List<AccountEntry> =
        rewards(day.activity) + building(day.activity) +
            listOfNotNull(if (day.relief != 0) AccountEntry("Repair relief", day.relief) else null)

    // The rows of today so far. Until the first statement the web gives
    // every town the shorter list.
    fun today(): List<AccountEntry> = activity(accounts.today, split = generated && accounts.days.isNotEmpty())

    // The rows of today, or of a day in an old save that has no statement.
    fun activity(a: Accounts.Activity, split: Boolean = generated): List<AccountEntry> =
        listOf(AccountEntry("Deliveries", a.deliveries)) + transit(a, split) +
            AccountEntry("Bus service", -a.costs) + rewards(a, split) + building(a)

    private fun transit(a: Accounts.Activity, split: Boolean = generated) =
        if (split) listOf(AccountEntry("Bus fares", a.fares), AccountEntry("Transit funding", a.funding))
        else listOf(AccountEntry("Fares and transit funding", a.fares + a.funding))

    private fun rewards(a: Accounts.Activity, split: Boolean = generated) =
        if (split) listOf(AccountEntry("Level grants", a.grants), AccountEntry("Letters", a.letters))
        else listOf(AccountEntry("Levels and letters", a.grants + a.letters))

    private fun building(a: Accounts.Activity) =
        listOf(AccountEntry("Roads after refunds", -a.roads), AccountEntry("Bus purchases", -a.purchases))

    companion object {
        fun read(game: Game) = TownBooks(Accounts.read(game), game.financeNotes(), game.generatedPlay())
    }
}

// What an edit costs, and what it adds to the daily upkeep.
fun price(cost: Int, upkeep: Int): String = dollars(cost, signed = false) + upkeepNote(upkeep)

// What an edit adds to the daily upkeep, to say after its price. Nothing
// when the upkeep stays as it was.
fun upkeepNote(upkeep: Int): String = if (upkeep == 0) "" else " · ${dollars(upkeep)}/day upkeep"
