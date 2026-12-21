package com.playroadwright

import com.playroadwright.towns.TownFileProvider
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class TownFilesTest {
    // A town sent in an earlier run is gone once the app starts again. One
    // sent in this run stays, for an app that reads it late.
    @Test
    fun `the app starts without the town files it sent before`() {
        val app = RuntimeEnvironment.getApplication()
        val folder = app.cacheDir.resolve(TownFileProvider.FOLDER).apply { mkdirs() }
        val old = folder.resolve("Old town.json").apply { writeText("{}") }
        Robolectric.setupContentProvider(TownFileProvider::class.java)
        assertFalse(old.exists())
        val sent = folder.apply { mkdirs() }.resolve("New town.json").apply { writeText("{}") }
        assertTrue(sent.exists())
    }
}
