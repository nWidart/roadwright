package com.playroadwright

import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.game.street
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// What TalkBack reads, checked on this machine: every button and toggle of
// the main screens has a name that says what it does and no second name
// joined to it, the Menu button reads as a button, the map is named for
// its town and zooms, and a sheet keeps TalkBack from what lies under it.
// It reads Compose's semantics, as the pictures do. Google's Accessibility
// Test Framework, through Roborazzi, would be a new dependency, and it
// checks touch sizes and contrast. It does not see a name joined to the
// words under it, or a sheet that lets TalkBack reach the bars, which are
// what went wrong here.
class TalkBackCheck : Pictures() {
    @Test
    fun `every control on the main screens says what it does`() = app {
        open(playtest("level-5"))
        step(1000)
        val problems = mutableListOf<String>()
        fun screen(name: String, show: () -> Unit, close: () -> Unit = { model.sheets.close() }) {
            show()
            problems += talkBackProblems().map { "$name: $it" }
            close()
            settle()
        }
        screen("play bar", {}, {})
        screen("menu", { click("Menu") }, { model.menu = false })
        screen("settings", { showSettings(model); waitFor("Sound & haptics") })
        screen("saved games", { showTowns(model); waitFor("Save a copy") })
        screen("town overview", { showOverview(model.progress, model.sheets); waitFor("Town statistics") })
        screen("goals", { showGoals(model.progress, model.sheets); waitFor("Goals") })
        screen("map layers", { click("Map layers") })
        screen("statistics", { click("Map layers"); click("Town statistics"); waitFor("Average trip time") })
        for ((tab, _) in roadTabs + roadToolsTab + layoutsTab) {
            screen("roads, $tab", { click("Roads"); click(tab) })
        }
        screen("buildings", { click("Buildings") })
        screen("street tool", { session.street(); settle() }, { session.stopDrawing() })
        screen("Towns & districts", { openAreas(model); settle() }, { session.stopDrawing() })
        assertEquals("TalkBack would stop on these", "", problems.joinToString("\n"))
    }

    // iOS marks the open Menu as selected. Android reads a selected button
    // as a checkbox, "not checked", so the name alone says it is open.
    @Test
    fun `the Menu button reads as a button and not a choice`() = app {
        for (name in listOf("Menu", "Close")) {
            val menu = find(name).second.config
            assertFalse("$name says it is selected", SemanticsProperties.Selected in menu)
            assertFalse("$name says it is on or off", SemanticsProperties.ToggleableState in menu)
            click(name)
        }
    }

    // The map is one place for TalkBack, named for its town. Its actions
    // zoom in and out about the middle and fit the town again.
    @Test
    fun `the map is named for its town and zooms`() = app {
        val map = activity.window.decorView.allViews().filterIsInstance<MapView>().single()
        fun action(label: String) {
            val info = map.createAccessibilityNodeInfo()
            val id = checkNotNull(info.actionList.singleOrNull { it.label == label }) { "The map has no $label" }.id
            assertTrue(map.performAccessibilityAction(id, null))
            settle()
        }
        assertEquals("Map of River crossing", map.createAccessibilityNodeInfo().contentDescription)
        action("Zoom in")
        val closer = checkNotNull(session.camera)
        action("Zoom out")
        assertEquals(closer.zoom * 0.7, session.camera!!.zoom, 1e-9)
        assertEquals(closer.x to closer.y, session.camera!!.x to session.camera!!.y)
        action("Fit town")
        assertNull(session.camera)
    }

    // The bars stay on screen under a sheet. TalkBack must not reach them,
    // or a swipe past the end of the sheet lands on the map's buttons.
    @Test
    fun `a sheet keeps TalkBack from the bars under it`() = app {
        assertTrue(heard("Menu"))
        click("Map layers")
        for (name in listOf("Menu", "Play", "Map layers", "Roads")) assertFalse("TalkBack reaches $name", heard(name))
        model.sheets.close()
        settle()
        assertTrue(heard("Menu"))
    }
}

// What TalkBack would find wrong on the screen now, one line for each
// thing it stops on. It reads the tree as TalkBack does, with each button
// merged into one node.
private fun Picture.talkBackProblems(): List<String> = talkBackWindows().flatMap { root ->
    root.allViews().filterIsInstance<ViewRootForTest>().flatMap { compose ->
        compose.updateSemanticsForTest()
        val owner = compose.semanticsOwner
        // The same nodes, each on its own, to tell a button's words from
        // the words of what it holds.
        val plain = owner.getAllSemanticsNodes(mergingEnabled = false).associateBy { it.id }
        owner.getAllSemanticsNodes(mergingEnabled = true).filterNot { it.unheard() }
            .mapNotNull { it.problem(plain[it.id]) }
    }
}

// Whether TalkBack reaches something that shows this text or description.
private fun Picture.heard(label: String): Boolean = talkBackWindows().any { root ->
    root.allViews().filterIsInstance<ViewRootForTest>().any { compose ->
        compose.updateSemanticsForTest()
        compose.semanticsOwner.getAllSemanticsNodes(mergingEnabled = true).filterNot { it.unheard() }.any {
            it.config.getOrNull(SemanticsProperties.ContentDescription)?.contains(label) == true ||
                it.config.getOrNull(SemanticsProperties.Text)?.any { text -> text.text == label } == true
        }
    }
}

private fun SemanticsNode.problem(plain: SemanticsNode?): String? {
    val config = config
    val words = config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
    val text = config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text }
    val typed = config.getOrNull(SemanticsProperties.EditableText)?.text
    val role = config.getOrNull(SemanticsProperties.Role)
    val acts = SemanticsActions.OnClick in config || SemanticsProperties.ToggleableState in config
    val name = (words + text + listOfNotNull(typed)).filter { it.isNotBlank() }
    val where = "${role ?: "node"} \"${name.joinToString(", ")}\" at ${boundsInRoot.topLeft}"
    // TalkBack reads a description on the button itself in place of its
    // own text, but reads the words of what the button holds after it. A
    // glyph's description inside the button is part of one row, as iOS
    // combines it.
    val own = plain?.config?.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
    val held = plain?.takeUnless { it.config.isClearingSemantics }?.children.orEmpty().flatMap { it.heldText() }
    return when {
        acts && name.isEmpty() -> "$where has no label"
        acts && typed == null && own.isNotEmpty() && held.isNotEmpty() -> "$where reads two names"
        else -> null
    }
}

// The words of a node and of what it holds, but not of what it hides.
private fun SemanticsNode.heldText(): List<String> =
    config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
        if (config.isClearingSemantics) emptyList() else children.flatMap { it.heldText() }

// TalkBack never reaches a node that it or a parent hides.
private fun SemanticsNode.unheard() = generateSequence(this) { it.parent }.any {
    SemanticsProperties.HideFromAccessibility in it.config
}

// The root view of every window on screen, from the bottom up: the
// activity, then dialogs and pop-ups. Android hides the list from apps.
private fun talkBackWindows(): List<View> {
    val global = Class.forName("android.view.WindowManagerGlobal")
    val instance = global.getMethod("getInstance").invoke(null)
    val names = global.getMethod("getViewRootNames").invoke(instance) as Array<*>
    val view = global.getMethod("getRootView", String::class.java)
    return names.map { view.invoke(instance, it) as View }
}

private fun View.allViews(): Sequence<View> = sequence {
    yield(this@allViews)
    if (this@allViews is ViewGroup) for (i in 0 until childCount) yieldAll(getChildAt(i).allViews())
}
