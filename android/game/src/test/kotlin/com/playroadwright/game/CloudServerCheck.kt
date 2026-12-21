package com.playroadwright.game

import com.playroadwright.game.cloud.CloudRequest
import com.playroadwright.game.cloud.CloudResponse
import com.playroadwright.game.cloud.Supabase
import com.playroadwright.game.cloud.lower
import java.io.IOException
import java.net.URI
import java.util.Base64
import java.util.UUID
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

// Ports ios/CloudServerCheck.swift. Exercise the real request builder and
// the disk queue with no account or network. Each call checks what the
// real server would refuse.
class CloudServer {
    val owner: UUID = UUID.randomUUID()
    private val objects = mutableMapOf<String, ByteArray>()
    private val rows = mutableListOf<JsonObject>()
    private var interrupted = false
    private var posts = 0
    private var failDownload = false
    var offline = false

    fun interruptNextUpload() {
        interrupted = true
    }

    fun failNextDownload() {
        failDownload = true
    }

    fun uploadCount() = posts

    fun respond(request: CloudRequest): CloudResponse {
        if (offline) throw IOException("Not connected to the internet")
        val url = URI(request.url)
        assertEquals(URI(Supabase.ROOT).host, url.host)
        assertTrue(request.headers["apikey"]?.startsWith("sb_publishable_") == true)
        val path = url.path
        val prefix = owner.lower + "/"
        fun json(data: JsonElement) = CloudResponse(200, data.toString().encodeToByteArray())
        fun body() = Json.parseToJsonElement(request.body!!.decodeToString()).jsonObject
        if (path == "/auth/v1/token") {
            val exchange = url.query == "grant_type=pkce"
            val fields = body()
            if (exchange) {
                assertEquals("example", fields["auth_code"]?.jsonPrimitive?.content)
                assertEquals(43, fields["code_verifier"]?.jsonPrimitive?.content?.length)
            } else {
                assertEquals("grant_type=refresh_token", url.query)
                assertEquals("first", fields["refresh_token"]?.jsonPrimitive?.content)
            }
            return json(buildJsonObject {
                put("user", buildJsonObject {
                    put("id", owner.toString().uppercase())
                    put("email", "player@example.com")
                })
                put("access_token", if (exchange) "expired" else "valid")
                put("refresh_token", if (exchange) "first" else "rotated")
                put("expires_at", if (exchange) 1.0 else System.currentTimeMillis() / 1000.0 + 3600)
            })
        }
        assertEquals("Bearer valid", request.headers["Authorization"])
        if (path == "/auth/v1/logout") {
            assertEquals("scope=local", url.query)
            return json(JsonObject(emptyMap()))
        }
        if (path == "/rest/v1/rpc/town_backups") {
            return json(buildJsonArray {
                rows.forEach(::add)
                add(buildJsonObject { put("details", JsonNull) })
                add(buildJsonObject { put("path", UUID.randomUUID().toString() + "/wrong.json") })
            })
        }
        if (request.method == "GET") {
            if (failDownload) {
                failDownload = false
                throw IOException("The network connection was lost")
            }
            val base = "/storage/v1/object/authenticated/towns/"
            assertTrue(path.startsWith(base + prefix))
            return CloudResponse(200, objects.getValue(path.removePrefix(base)))
        }
        if (request.method == "DELETE") {
            assertEquals("/storage/v1/object/towns", path)
            for (gone in body().getValue("prefixes").jsonArray.map { it.jsonPrimitive.content }) {
                assertTrue(gone.startsWith(prefix))
                objects.remove(gone)
                rows.removeAll { it["path"]?.jsonPrimitive?.content == gone }
            }
            return json(JsonArray(emptyList()))
        }
        val base = "/storage/v1/object/towns/"
        assertTrue(path.startsWith(base + prefix) && request.method == "POST")
        assertEquals("false", request.headers["x-upsert"])
        assertEquals("application/json", request.headers["Content-Type"])
        val key = path.removePrefix(base)
        val metadata = Base64.getDecoder().decode(request.headers.getValue("x-metadata"))
        assertNull(objects[key])
        objects[key] = request.body!!
        rows.add(0, buildJsonObject {
            put("path", key)
            put("saved_at", "2026-03-19T13:29:11.111+00:00")
            put("details", Json.parseToJsonElement(metadata.decodeToString()))
        })
        posts += 1
        if (interrupted) {
            interrupted = false
            throw IOException("The network connection was lost")
        }
        return json(buildJsonObject { put("Key", JsonPrimitive(key)) })
    }
}
