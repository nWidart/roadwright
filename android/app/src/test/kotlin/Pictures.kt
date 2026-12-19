package com.playroadwright

import android.os.Looper
import android.view.View
import android.view.ViewGroup
import androidx.lifecycle.ViewModelProvider
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RobolectricDeviceQualifiers
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import java.io.File
import java.time.Duration
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowChoreographer

// Pictures of the app for reviews, drawn on this machine. Robolectric runs
// the real activity with Android's own graphics code, and the host Rust
// library supplies the town. Each picture starts the app afresh, with no
// saved towns, so it opens River crossing as a first launch does.
//
// Extend this class and take pictures by name:
//
//     @Test fun bridge() = picture("bridge") { open(playtest("level-5")) }
//
// scripts/android-shots.sh writes them all to target/mobile/android/shots.
// A method can add to the phone: @Config(qualifiers = "+land") turns it.
@RunWith(RobolectricTestRunner::class)
// Robolectric 4.18 knows SDK 37, but the app behaves as SDK 36.
@Config(sdk = [36], qualifiers = RobolectricDeviceQualifiers.Pixel7)
abstract class Pictures {
    // Start the app, wait for the town, run `setup`, wait for the map to be
    // drawn and write the screen to `name`.png.
    @OptIn(ExperimentalRoborazziApi::class)
    fun picture(name: String, setup: Picture.() -> Unit = {}) {
        // Draw a frame every 16 ms of the test's clock, as a phone does.
        // Robolectric otherwise draws each frame the moment it is asked
        // for, and traffic, which asks for the next frame as it draws one,
        // would never let the main thread rest.
        ShadowChoreographer.setPaused(true)
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(16))
        // Each test has an app of its own, with empty folders. Lifecycle
        // keeps the first app it saw, and that app's towns, in a static
        // factory that makes the view models. Forget it.
        ViewModelProvider.AndroidViewModelFactory::class.java.getDeclaredField("_instance")
            .apply { isAccessible = true }.set(null, null)
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup()
        try {
            val picture = Picture(activity.get())
            picture.settle()
            picture.setup()
            picture.settle()
            captureScreenRoboImage(File(System.getProperty("roadwright.shots"), "$name.png").path)
        } finally {
            // Let the town save, or the next picture's app waits for it.
            activity.pause().stop().destroy()
            Picture.run("the town to save") { PlayModel.closing?.isActive != true }
        }
    }

    // A town file from the web game's playtests, such as "level-25".
    fun playtest(name: String): ByteArray =
        File(System.getProperty("roadwright.playtests"), "$name.json").readBytes()
}

// The app while a picture is set up.
class Picture(activity: MainActivity) {
    private val root: View = activity.window.decorView
    val model: PlayModel = ViewModelProvider(activity)[PlayModel::class.java]
    val session: Session get() = model.session

    // Open a town file in place of River crossing.
    fun open(town: ByteArray) {
        settle()
        session.load(Source.Import(town))
        settle()
    }

    // Play the town for this many steps, then pause it.
    fun play(steps: Int) {
        settle()
        val start = session.status!!.tick
        session.playing = true
        run("the town to play $steps steps") { session.status!!.tick >= start + steps.toUInt() }
        session.playing = false
    }

    // Run the main thread until the town is open and the map shows it
    // with every picture painted.
    fun settle() {
        // Compose makes the map view in its first frame.
        run("the map to be drawn") { !session.loading && root.overview()?.settled(session.map) == true }
        // A few frames more, for Compose to lay out what came with the town.
        frames(Duration.ofMillis(200))
        session.error?.let { error("The town showed an error: $it") }
    }

    internal companion object {
        // Run the main thread, frame by frame, until `done`. The map is
        // painted on other threads, which run at their own pace.
        fun run(what: String, done: () -> Boolean) {
            val deadline = System.nanoTime() + 60_000_000_000
            while (!done()) {
                check(System.nanoTime() < deadline) { "Gave up waiting for $what" }
                frames(Duration.ofMillis(16))
                Thread.sleep(5)
            }
        }

        fun frames(time: Duration) = shadowOf(Looper.getMainLooper()).idleFor(time)
    }
}

private fun View.overview(): OverviewView? = when (this) {
    is OverviewView -> this
    is ViewGroup -> (0 until childCount).firstNotNullOfOrNull { getChildAt(it).overview() }
    else -> null
}
