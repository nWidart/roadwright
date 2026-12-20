package com.playroadwright.game

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Base64
import java.util.UUID
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonPrimitive

// What the server keeps beside each backup, as the web game writes it.
@Serializable
data class BackupDetails(
    val id: String,
    val revision: String,
    val title: String,
    val people: UInt,
    val format: UInt,
    val build: String,
)

// One revision of a town, ready to go up. `build` names the app that sent it.
class TownUpload(slot: Slot, link: BackupLink, val body: ByteArray, build: String) {
    val details: BackupDetails

    init {
        if (body.size > 50 * 1024 * 1024) throw CloudError(CloudError.Reason.TOO_LARGE)
        val header = Supabase.json.parseToJsonElement(body.decodeToString()) as JsonObject
        val people = header.getValue("people").jsonPrimitive.content.toUInt()
        val game = (header.getValue("game") as JsonPrimitive).content
        // The save starts with its format number.
        val prefix = runCatching { Base64.getDecoder().decode(game.take(8)) }.getOrNull()
        if (prefix == null || prefix.size < 4) throw TownError(TownError.Reason.DAMAGED)
        val format = ByteBuffer.wrap(prefix).order(ByteOrder.LITTLE_ENDIAN).int.toUInt()
        details = BackupDetails(link.id.lower, link.revision.lower, slot.title, people, format, build)
    }
}

// One backup on the server.
@Serializable
data class CloudTown(
    val path: String,
    @SerialName("saved_at") val savedAt: String,
    val details: BackupDetails,
) {
    val id: String get() = path

    // Only a file in the account's own folder, named by a UUID.
    fun belongs(owner: UUID): Boolean {
        val parts = path.split("/")
        return parts.size == 2 && parts[0] == owner.lower && parts[1].endsWith(".json") &&
            uuidName.matches(parts[1].dropLast(5))
    }

    companion object {
        private val uuidName = Regex("[0-9A-Fa-f]{8}(-[0-9A-Fa-f]{4}){3}-[0-9A-Fa-f]{12}")

        // Keep the latest three revisions of a town for each save format.
        fun obsolete(rows: List<CloudTown>, details: BackupDetails): List<String> =
            rows.filter { it.details.id == details.id && it.details.format == details.format }.drop(3).map { it.path }
    }
}

// The server lists revisions newest first. Renamed towns share a history,
// while two different towns can have the same title.
data class CloudGame(val latest: CloudTown, val earlier: List<CloudTown> = emptyList()) {
    val id: String get() = latest.details.id

    companion object {
        fun group(rows: List<CloudTown>): List<CloudGame> =
            rows.groupBy { it.details.id }.values.map { CloudGame(it.first(), it.drop(1)) }
    }
}
