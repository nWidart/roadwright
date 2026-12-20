package com.playroadwright.game

import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.jupiter.api.Assumptions.assumeTrue

// The Android hop of the round trip between the three games, which
// scripts/interop.sh runs. It imports each town file into a fresh
// TownStore, as Import does, writes a summary of what the app reads from
// it, plays some ticks, saves, and writes the slot's file, which is what
// Export shares. Without a folder to read it does nothing.
class InteropCheck {
    @Test
    fun hop() {
        val input = System.getProperty("roadwright.interop.input").orEmpty()
        assumeTrue(input.isNotEmpty(), "Only scripts/interop.sh runs the round trip.")
        val output = File(System.getProperty("roadwright.interop.output")).also { it.mkdirs() }
        val ticks = System.getProperty("roadwright.interop.ticks").toInt()
        val towns = File(input).listFiles { file -> file.name.endsWith(".json") && !file.name.endsWith(".summary.json") }!!
        check(towns.isNotEmpty()) { "No towns in $input" }
        for (file in towns.sortedBy { it.name }) {
            val root = Files.createTempDirectory("roadwright-interop").toFile()
            try {
                val store = TownStore(root)
                val town = store.add(file.readBytes())
                File(output, file.nameWithoutExtension + ".summary.json").writeText(summary(town))
                var left = ticks
                while (left > 0) {
                    val steps = minOf(left, UShort.MAX_VALUE.toInt())
                    town.game.advance(steps.toUShort())
                    left -= steps
                }
                store.save(town)
                File(output, file.name).writeBytes(store.raw(town.id))
            } finally {
                root.deleteRecursively()
            }
        }
    }

    // The same fields as summary() in scripts/interop.mjs.
    private fun summary(town: Town): String {
        val status = town.game.advance(0u)
        val map = town.game.map()
        val mission = town.game.progression().mission
        fun count(json: String) = (Json.parseToJsonElement(json) as JsonArray).size
        return buildJsonObject {
            put("name", town.name)
            put("map", town.mapTitle)
            put("level", status.level.toLong())
            put("budget", status.budget)
            put("clock", status.clock)
            put("people", status.people.toLong())
            put("roads", map.oneWay.size)
            put("buildings", map.buildings.size / 6)
            put("tokens", map.tiles[5].toInt())
            put("lines", count(town.game.busLines()))
            put("stops", count(town.game.busStops()))
            put("goal", mission?.let {
                buildJsonObject {
                    put("unplaced", it.unplaced.toLong())
                    put("completed", it.completed.toLong())
                    put("total", it.total.toLong())
                    put("tally", it.challenge?.tally)
                }
            } ?: JsonNull)
        }.toString()
    }
}
