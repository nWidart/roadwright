package com.playroadwright.game

import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownError
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.readTownFile
import java.io.InputStream
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

// A town file from another app is read in parts, and never past the limit.
class ReadTownFileTest {
    private fun bytes(count: Int) = ByteArray(count) { (it % 251).toByte() }

    @Test
    fun `reads a file up to the limit`() {
        for (count in listOf(0, 1, 65_535, 65_536, 65_537, 200_000)) {
            val data = bytes(count)
            assertContentEquals(data, readTownFile(data.inputStream(), limit = 200_000))
            assertContentEquals(data, readTownFile(data.inputStream(), count.toLong(), limit = 200_000))
        }
    }

    @Test
    fun `stops one part past the limit`() {
        var read = 0
        val endless = object : InputStream() {
            override fun read() = throw AssertionError("Read in parts")
            override fun read(b: ByteArray, off: Int, len: Int): Int {
                read += len
                return len
            }
        }
        val refused = assertFailsWith<TownError> { readTownFile(endless, limit = 200_000) }
        assertEquals(TownError.Reason.IMPORT_TOO_LARGE, refused.reason)
        assertTrue(read <= 200_000 + 65_536)
        assertFailsWith<TownError> { readTownFile(bytes(200_001).inputStream(), limit = 200_000) }
    }

    @Test
    fun `refuses a file whose size is too large before reading it`() {
        val untouched = object : InputStream() {
            override fun read() = throw AssertionError("Never read")
        }
        val refused = assertFailsWith<TownError> { readTownFile(untouched, 200_001L, limit = 200_000) }
        assertEquals("Choose a town file smaller than 16 MiB.", refused.message)
    }

    // Only a file from another app has the smaller limit. A town of the
    // app's own opens and saves up to the limit of iOS and the web.
    @Test
    fun `the import limit leaves local towns alone`() {
        assertEquals(16 * 1024 * 1024, TownStore.IMPORT_LIMIT)
        assertEquals(64 * 1024 * 1024, TownStore.LIMIT)
        val untouched = object : InputStream() {
            override fun read() = throw AssertionError("Never read")
        }
        val refused = assertFailsWith<TownError> { readTownFile(untouched, TownStore.IMPORT_LIMIT + 1L) }
        assertEquals("Choose a town file smaller than 16 MiB.", refused.message)
        // Past the import limit, a local file is read and found damaged,
        // not refused for its size.
        val local = assertFailsWith<TownError> { Town.open(UUID.randomUUID(), ByteArray(TownStore.IMPORT_LIMIT + 1)) }
        assertEquals(TownError.Reason.DAMAGED, local.reason)
        val huge = assertFailsWith<TownError> { Town.open(UUID.randomUUID(), ByteArray(TownStore.LIMIT + 1)) }
        assertEquals(TownError.Reason.TOO_LARGE, huge.reason)
    }
}
