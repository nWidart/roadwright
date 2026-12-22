package com.playroadwright

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PaintedAheadCheck {
    @Test
    fun `a frame never waits for a picture and shows the nearest one meanwhile`() {
        val go = CountDownLatch(1)
        val done = CountDownLatch(2)
        val threads = mutableSetOf<Thread>()
        val sizes = PaintedAhead<Int, String> { size ->
            if (size != 2) go.await()
            threads += Thread.currentThread()
            "size $size"
        }
        sizes.watchers += done::countDown
        assertNull(sizes.nearest { 0f })
        sizes.paintNow(2)
        assertEquals("size 2", sizes.get(2))
        // Nobody has painted 5 yet, and asking for it does not paint it here.
        assertNull(sizes.get(5))
        sizes.ask(9)
        assertTrue(!sizes.idle)
        assertEquals("size 2", sizes.nearest { abs(it - 5).toFloat() })
        threads.clear()
        go.countDown()
        assertTrue(done.await(10, TimeUnit.SECONDS))
        assertTrue(sizes.idle)
        assertEquals("size 5", sizes.get(5))
        assertEquals("size 9", sizes.nearest { abs(it - 8).toFloat() })
        for (thread in threads) assertNotSame(Thread.currentThread(), thread)
    }

    // A frame asks again for a picture that did not fit in memory. To draw
    // that frame because the picture failed would never end.
    @Test
    fun `a picture that does not fit wakes nobody`() {
        var fits = false
        var woken = 0
        val sizes = PaintedAhead<Int, String>(Dispatchers.Unconfined) { if (fits) "size $it" else throw OutOfMemoryError() }
        sizes.watchers += { woken++ }
        assertNull(sizes.get(1))
        assertEquals(0, woken)
        assertTrue(sizes.idle)
        fits = true
        sizes.ask(1)
        assertEquals(1, woken)
        assertEquals("size 1", sizes.get(1))
    }
}
