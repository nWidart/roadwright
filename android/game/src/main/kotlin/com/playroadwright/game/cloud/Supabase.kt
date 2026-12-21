package com.playroadwright.game.cloud

import com.playroadwright.game.towns.UuidText
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.util.Base64
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runInterruptible
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray

class CloudError(val reason: Reason) : Exception(reason.name) {
    enum class Reason { LOGIN, EXPIRED, UNAVAILABLE, TOO_LARGE }
}

// One call to the server, and what it answered: the status and the body.
class CloudRequest(val url: String, val method: String, val headers: Map<String, String>, val body: ByteArray?)

class CloudResponse(val status: Int, val body: ByteArray)

// The Google login that Supabase hands out, kept between launches.
@Serializable
class Login(
    val user: User,
    @SerialName("access_token") val accessToken: String,
    @SerialName("refresh_token") val refreshToken: String,
    // Seconds since 1970.
    @SerialName("expires_at") val expiresAt: Double,
) {
    @Serializable
    class User(@Serializable(UuidText::class) val id: UUID, val email: String? = null)

    // The login as the app keeps it on the phone.
    fun encode(): String = Supabase.json.encodeToString(this)

    companion object {
        fun decode(text: String): Login = Supabase.json.decodeFromString(text)
    }
}

// The cloud saves of the web game: Supabase sign-in, the private `towns`
// bucket and the `town_backups` call. `send` makes each call. The checks
// put a fake server there, so they need no account or network.
class Supabase(private val send: suspend (CloudRequest) -> CloudResponse = ::http) {
    private suspend fun request(
        path: String, login: Login? = null, method: String = "POST", body: ByteArray? = null,
        metadata: BackupDetails? = null, expiredOn400: Boolean = false,
    ): ByteArray {
        currentCoroutineContext().ensureActive()
        val headers = buildMap {
            put("apikey", KEY)
            put("Content-Type", "application/json")
            if (login != null) put("Authorization", "Bearer " + login.accessToken)
            if (metadata != null) {
                put("x-upsert", "false")
                put("x-metadata", Base64.getEncoder().encodeToString(json.encodeToString(metadata).encodeToByteArray()))
            }
        }
        val response = send(CloudRequest(ROOT + path, method, headers, body))
        currentCoroutineContext().ensureActive()
        val status = response.status
        if (status == 401 || (status == 400 && expiredOn400)) {
            throw CloudError(CloudError.Reason.EXPIRED)
        }
        if (status !in 200..299) throw CloudError(CloudError.Reason.UNAVAILABLE)
        return response.body
    }

    private fun fields(vararg pairs: Pair<String, String>) = json.encodeToString(mapOf(*pairs)).encodeToByteArray()

    suspend fun exchange(attempt: GoogleLogin, code: String): Login {
        val body = fields("auth_code" to code, "code_verifier" to attempt.verifier)
        return json.decodeFromString(request("auth/v1/token?grant_type=pkce", body = body).decodeToString())
    }

    suspend fun refresh(login: Login): Login {
        val body = fields("refresh_token" to login.refreshToken)
        val next = json.decodeFromString<Login>(request("auth/v1/token?grant_type=refresh_token", body = body, expiredOn400 = true).decodeToString())
        if (next.user.id != login.user.id) throw CloudError(CloudError.Reason.EXPIRED)
        return next
    }

    suspend fun signOut(login: Login) {
        request("auth/v1/logout?scope=local", login)
    }

    suspend fun history(login: Login): List<CloudTown> {
        val data = request("rest/v1/rpc/town_backups", login, body = "{}".encodeToByteArray())
        // A missing or malformed metadata row must not hide every other backup.
        val rows = json.parseToJsonElement(data.decodeToString()) as JsonArray
        return rows.mapNotNull { runCatching { json.decodeFromJsonElement(CloudTown.serializer(), it) }.getOrNull() }
            .filter { it.belongs(login.user.id) }
    }

    suspend fun upload(town: TownUpload, login: Login) {
        val path = login.user.id.lower + "/" + UUID.randomUUID().lower + ".json"
        request("storage/v1/object/towns/$path", login, body = town.body, metadata = town.details)
    }

    suspend fun download(town: CloudTown, login: Login): ByteArray {
        if (!town.belongs(login.user.id)) throw CloudError(CloudError.Reason.UNAVAILABLE)
        return request("storage/v1/object/authenticated/towns/" + town.path, login, method = "GET")
    }

    suspend fun prune(paths: List<String>, login: Login) {
        request("storage/v1/object/towns", login, method = "DELETE", body = json.encodeToString(mapOf("prefixes" to paths)).encodeToByteArray())
    }

    companion object {
        // The same public project and publishable key as the web game and iOS.
        const val ROOT = "https://ienrycujfilsxgwsejfk.supabase.co/"
        private const val KEY = "sb_publishable_762l_zQMqN_7jiq4lOEiVw_ijI9gqDU"

        internal val json = Json { ignoreUnknownKeys = true }

        // Make the call with the platform's own HTTP client, off the main
        // thread. An interrupt does not wake a socket that waits for the
        // answer, so a cancelled call closes its connection, and the wait
        // ends at once.
        internal suspend fun http(request: CloudRequest): CloudResponse = coroutineScope {
            val connection = URI(request.url).toURL().openConnection() as HttpURLConnection
            val closer = launch {
                try {
                    awaitCancellation()
                } finally {
                    connection.disconnect()
                }
            }
            try {
                runInterruptible(Dispatchers.IO) {
                    connection.requestMethod = request.method
                    connection.connectTimeout = 45_000
                    connection.readTimeout = 45_000
                    connection.useCaches = false
                    for ((name, value) in request.headers) connection.setRequestProperty(name, value)
                    request.body?.let { body ->
                        connection.doOutput = true
                        connection.setFixedLengthStreamingMode(body.size)
                        connection.outputStream.use { it.write(body) }
                    }
                    val status = connection.responseCode
                    if (status < 0) throw IOException("No HTTP answer")
                    val stream = if (status >= 400) connection.errorStream else connection.inputStream
                    CloudResponse(status, stream?.use { it.readBytes() } ?: ByteArray(0))
                }
            } catch (failure: IOException) {
                // The closed connection's error, when the call was cancelled.
                currentCoroutineContext().ensureActive()
                throw failure
            } finally {
                closer.cancel()
            }
        }
    }
}

// Supabase names files and accounts in small letters.
internal val UUID.lower: String get() = toString().lowercase()
