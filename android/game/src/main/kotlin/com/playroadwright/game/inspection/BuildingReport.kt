package com.playroadwright.game.inspection

import com.playroadwright.game.map.Point
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The report comes from the same Rust serializer as the web building panel.
@Serializable
data class BuildingReport(
    val id: String,
    val name: String,
    val kind: String,
    val model: Int,
    private val at: List<Float>,
    val taken: Int,
    val places: Int,
    val shopping: Int,
    val shoppers: Int,
    val satisfaction: Float,
    @SerialName("has_trip") val hasTrip: Boolean,
    val takes: List<String>,
    val makes: String? = null,
    val stock: String? = null,
    val supplied: List<String>? = null,
    val needs: List<Need>,
    val people: List<Person>,
) {
    @Serializable
    data class Need(
        val title: String,
        val state: String,
        val why: String,
        val cost: Float,
        val fix: String? = null,
        private val focus: List<Float>? = null,
    ) {
        val point: Point? get() = focus?.point(0)
    }

    @Serializable
    data class Person(
        val id: String,
        val name: String,
        val doing: String,
        val feeling: String,
        val drive: Float? = null,
        private val other: List<Float>? = null,
        val here: Boolean,
        val works: Boolean,
        val driving: Boolean,
        val letter: Boolean,
    ) {
        // The other end of their commute: work for a resident, home for a worker.
        val otherPoint: Point? get() = other?.point(0)
    }

    // Its middle.
    val point: Point get() = at.point(0)

    val provisional: Boolean get() = !hasTrip || needs.any { it.state == "pending" }
    val residents: Boolean get() = kind == "home"
    val occupancy: String get() = "$taken of $places ${if (residents) "residents" else "workers"}"

    companion object {
        private val json = Json { ignoreUnknownKeys = true }

        fun read(text: String): BuildingReport? = try {
            json.decodeFromString<BuildingReport>(text)
        } catch (_: IllegalArgumentException) {
            null
        }
    }
}
