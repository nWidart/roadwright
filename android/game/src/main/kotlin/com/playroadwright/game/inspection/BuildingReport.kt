package com.playroadwright.game.inspection

import com.playroadwright.game.map.Point
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The report comes from the same Rust serializer as the web building panel.
// The words of the panel come beside it, in `BuildingNotes`.
@Serializable
data class BuildingReport(
    val id: String,
    val name: String,
    val kind: String,
    val model: Int,
    private val at: List<Float>,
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
        // Whether they stand still in a jam.
        val stuck: Boolean,
        private val other: List<Float>? = null,
        val letter: Boolean,
    ) {
        // The other end of their commute: work for a resident, home for a worker.
        val otherPoint: Point? get() = other?.point(0)
    }

    // Its middle.
    val point: Point get() = at.point(0)

    val residents: Boolean get() = kind == "home"

    companion object {
        private val json = Json { ignoreUnknownKeys = true }

        fun read(text: String): BuildingReport? = try {
            json.decodeFromString<BuildingReport>(text)
        } catch (_: IllegalArgumentException) {
            null
        }
    }
}
