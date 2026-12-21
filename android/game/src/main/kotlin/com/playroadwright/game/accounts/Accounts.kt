package com.playroadwright.game.accounts

import java.text.NumberFormat
import java.util.Locale
import kotlin.math.abs
import kotlin.math.sign
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.Status

// An amount of money, as every screen writes it. A gain only gets its plus
// sign where a loss could stand beside it.
fun dollars(value: Int, signed: Boolean = true): String =
    sign(value.sign, signed) + "$" + grouping().format(abs(value.toLong()))

// The same for an amount that need not be whole, such as a forecast.
fun dollars(value: Double, signed: Boolean = true): String =
    sign(value.sign.toInt(), signed) + "$" + format("amount") { NumberFormat.getNumberInstance(it) }.format(abs(value))

private fun sign(sign: Int, signed: Boolean) = if (sign < 0) "−" else if (signed && sign > 0) "+" else ""

// A count with the separators of the phone's language.
fun wholeNumber(value: Long): String = grouping().format(value)

// A number with one decimal, such as seconds or a factor.
fun tenths(value: Float): String = format("tenths") { decimals(NumberFormat.getNumberInstance(it), 1) }.format(value)

// A share from 0 to 1, as a percentage.
fun percent(value: Float, digits: Int = 1): String =
    format("percent $digits") { decimals(NumberFormat.getPercentInstance(it), digits) }.format(value)

private fun decimals(format: NumberFormat, digits: Int) =
    format.apply { minimumFractionDigits = digits; maximumFractionDigits = digits }

// Making a formatter is slow, and the bar asks for one with every step.
// Keep each kind for each thread, and make new ones when the language
// changes.
private val formats = ThreadLocal<Pair<Locale, MutableMap<String, NumberFormat>>>()

private fun format(kind: String, make: (Locale) -> NumberFormat): NumberFormat {
    val locale = Locale.getDefault()
    val made = formats.get()?.takeIf { it.first == locale }?.second
        ?: mutableMapOf<String, NumberFormat>().also { formats.set(locale to it) }
    return made.getOrPut(kind) { make(locale) }
}

private fun grouping(): NumberFormat = format("whole") { NumberFormat.getIntegerInstance(it) }

// What the bar at the top shows for the town's money.
val Status.budgetLabel: String get() = if (freeBuild) "Free build" else dollars(budget, signed = false)

// The budget as the iOS overview writes it, with a debt as $-1,234.
fun overviewBudget(value: Int): String = "$" + wholeNumber(value.toLong())

// The same report as the web game's finance window. Ported from the iOS
// Accounts.
@Serializable
data class Accounts(
    val cash: Int,
    val free: Boolean,
    val unfunded: Int,
    val today: Activity,
    val todayNet: Int,
    val days: List<Statement>,
    val previous: Previous? = null,
    val forecast: Forecast,
) {
    // The cash a week from now, if every day goes as forecast.
    val week: Double get() = cash + 7 * forecast.operating

    @Serializable
    data class Activity(
        val deliveries: Int, val letters: Int, val grants: Int, val fares: Int,
        val funding: Int, val costs: Int, val purchases: Int, val roads: Int,
    ) {
        val entries: List<AccountEntry>
            get() = listOf(
                AccountEntry("Deliveries", deliveries),
                AccountEntry("Bus fares", fares),
                AccountEntry("Transit funding", funding),
                AccountEntry("Bus service", -costs),
                AccountEntry("Level rewards", grants),
                AccountEntry("Letters", letters),
                AccountEntry("Roads after refunds", -roads),
                AccountEntry("Bus purchases", -purchases),
            )
    }

    @Serializable
    data class Assessment(val residential: Int, val commercial: Int, val maintenance: Int)

    // One day, as it was paid at midnight.
    @Serializable
    data class Statement(
        val day: Int,
        val free: Boolean,
        val activity: Activity,
        val assessment: Assessment,
        val base: Int, val workers: Int, val toll: Int, val relief: Int, val operating: Int, val net: Int,
    ) {
        val entries: List<AccountEntry>
            get() = activity.entries + listOfNotNull(
                AccountEntry("Daily grant", base),
                AccountEntry("On-time workers", workers),
                AccountEntry("Tolls", toll),
                AccountEntry("Residential tax", assessment.residential),
                AccountEntry("Commercial tax", assessment.commercial),
                AccountEntry("Road upkeep", -assessment.maintenance),
                if (relief > 0) AccountEntry("Repair relief", relief) else null,
            )
    }

    // Some older saves only have a midnight payment and possibly a ledger.
    @Serializable
    data class Previous(val day: Int, val earned: Int, val activity: Activity? = null, val net: Int? = null)

    @Serializable
    data class Forecast(
        val samples: Int, val base: Int, val workers: Int, val toll: Int, val deliveries: Int, val transit: Int,
        val assessment: Assessment,
        val service: Double,
        val operating: Double,
    ) {
        // Variable income waits for a full paid day.
        fun variable(amount: Int): String = if (samples == 0) "Pending" else dollars(amount)
    }

    companion object {
        private val json = Json { ignoreUnknownKeys = true }

        // Read the town's report. It changes nothing in the town.
        fun read(game: Game): Accounts = decode(game.accounts())

        internal fun decode(report: String): Accounts = json.decodeFromString(report)
    }
}

data class AccountEntry(val title: String, val amount: Int)

val List<AccountEntry>.income: Int get() = sumOf { maxOf(0, it.amount) }
val List<AccountEntry>.expenses: Int get() = sumOf { -minOf(0, it.amount) }

// All daily bars meet at zero, even when every day made a loss. In points.
class AccountScale(values: List<Int>) {
    val zero: Double
    private val unit: Double

    init {
        val high = maxOf(0, values.maxOrNull() ?: 0)
        val low = minOf(0, values.minOrNull() ?: 0)
        unit = HEIGHT / maxOf(1, high - low)
        zero = if (high == low) HEIGHT / 2 else high * unit
    }

    fun length(value: Int): Double = abs(value) * unit

    companion object {
        const val HEIGHT = 54.0
    }
}
