package com.playroadwright.game

import java.io.InputStream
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
        assertEquals(TownError.Reason.TOO_LARGE, refused.reason)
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
}
