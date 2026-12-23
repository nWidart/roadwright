package com.playroadwright

import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsConfiguration
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import com.playroadwright.areas.openAreas
import com.playroadwright.game.letters.readMark
import com.playroadwright.game.letters.LetterMark
import com.playroadwright.game.Source
import com.playroadwright.game.land.LandTile
import com.playroadwright.game.roads.street
import com.playroadwright.game.towns.Camera
import com.playroadwright.land.showLand
import com.playroadwright.layouts.layoutsTab
import com.playroadwright.progression.OverviewTop
import com.playroadwright.progression.showGoals
import com.playroadwright.progression.showOverview
import com.playroadwright.roads.advanced.roadToolsTab
import com.playroadwright.roads.roadTabs
import com.playroadwright.settings.showSettings
import com.playroadwright.towns.showTowns
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf
import uniffi.roadwright_native.InspectionRequest

// What TalkBack reads, checked on this machine: every button and toggle of
// the main screens has a name that says what it does and no second name
// joined to it, every tab, switch and choice says its state, the Menu
// button reads as a button, the map is named for its town and zooms, and a
// sheet says it opened and keeps TalkBack from what lies under it.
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
        screen("town overview", { showOverview(model.progress, model.sheets); waitFor("Statistics") })
        screen("goals", { showGoals(model.progress, model.sheets); waitFor("Goals") })
        screen("map layers", { click("Map layers") })
        screen("statistics", { click("Map layers"); click("Statistics"); waitFor("Average trip time") })
        for ((tab, _) in roadTabs + roadToolsTab + layoutsTab) {
            screen("roads, $tab", { click("Roads"); click(tab) })
        }
        screen("buildings", { click("Buildings") })
        screen("street tool", { session.street(); settle() }, { session.stopDrawing() })
        screen("Towns & districts", { openAreas(model); settle() }, { session.stopDrawing() })
        // A made-up town has the guided card, a window for each level and
        // a road report.
        play("level-2")
        waitFor("Follow worker")
        screen("guided card", {}, {})
        screen("guided goals", { showGoals(model.progress, model.sheets); waitFor("Goals") })
        play("level-4")
        screen("new level", { step(600); find("Continue") }, { model.progress.closeLevelUp() })
        play("last-token")
        screen("map tiles", { showLand(model.progress, model.sheets); waitForStart("Tap a +") })
        screen("scouted tile", {
            showLand(model.progress, model.sheets)
            waitForStart("Tap a +")
            session.land.select(LandTile(-1, -1))
            waitFor("Copper mine")
        })
        screen("site on the map", { session.land.run { locate(scout!!.sites[0]) }; settle() }, { session.land.hideSite() })
        play("day-12")
        screen("day card", { step(1801) }, { model.progress.daily = null })
        screen("road report", {
            showOverview(model.progress, model.sheets, OverviewTop.ROADS)
            waitFor("Road report")
        })
        fun card(entity: InspectionRequest, people: Boolean = false) {
            model.inspection.inspect(entity)
            settle()
            model.inspection.run { inspector = inspector.opened(true).copy(people = people) }
            settle()
        }
        val home = session.map!!.snapshot.buildings.chunked(6).first { it[3] == 0f }
        val place = InspectionRequest.Map(home[0], home[1], 1f)
        screen("needs of a home", { card(place) }, { model.inspection.dismiss() })
        screen("residents", { card(place, people = true) }, { model.inspection.dismiss() })
        val letter = model.inspection.letters.open.first { "noise" in it.said }
        screen("noise letter", {
            // Only the pin of a letter leads to the route it is about.
            model.inspection.readMark(LetterMark.Envelope(letter))
            settle()
            find("Show freight route")
        }, {})
        screen("freight route", { click("Show freight route"); find("Show letter") }, { model.inspection.dismiss() })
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
        val map = map()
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
        assertEquals(closer.zoom * MapView.ZOOM_STEP, session.camera!!.zoom, 1e-9)
        assertEquals(closer.x to closer.y, session.camera!!.x to session.camera!!.y)
        action("Fit town")
        assertNull(session.camera)
    }

    private fun Picture.turnOn() =
        shadowOf(map.context.getSystemService(AccessibilityManager::class.java)).apply { setEnabled(true) }

    // What a finger that rests on the map reads, for one who cannot see
    // where to put it. The map looks around and says what is there.
    @Test
    fun `the map reads what is in the middle`() = app {
        val home = session.map!!.lots.first { it.plot.model == 0u }.plot
        val map = map()
        session.camera = Camera(home.x.toDouble(), home.y.toDouble(), 1.6)
        settle()
        val talkBack = turnOn()
        fun said() = talkBack.sentAccessibilityEvents
            .filter { it.eventType == AccessibilityEvent.TYPE_ANNOUNCEMENT }.map { it.text.joinToString() }
        fun action(label: String) {
            val before = said().size
            val id = map.createAccessibilityNodeInfo().actionList.single { it.label == label }.id
            assertTrue(map.performAccessibilityAction(id, null))
            Picture.run("the answer to $label") { said().size > before }
        }
        action("Read what is in the middle")
        assertTrue(said().last(), said().last().startsWith("Small residential"))
        repeat(8) { action("Look left") }
        assertEquals("Nothing here", said().last())
        assertTrue(session.camera!!.x < home.x)
        repeat(8) { action("Look right") }
        assertEquals(home.x.toDouble(), session.camera!!.x, 1e-3)
        assertEquals(said().first(), said().last())
    }

    // The map only draws its worst junctions. TalkBack finds each by its
    // number and can bring it to the middle.
    @Test
    fun `the worst junctions are read and found`() = app {
        open(playtest("level-18"))
        step(250)
        turnOn()
        settle()
        val ring = model.study.marks.rings.single()
        val (_, node) = find("1. Worst junction, ${ring.label}")
        assertTrue(node.config[SemanticsActions.OnClick].action!!())
        settle()
        assertEquals(ring.x.toDouble() to ring.y.toDouble(), session.camera!!.x to session.camera!!.y)
        click("Buildings")
        assertFalse("A sheet hides it", heard("1. Worst junction, ${ring.label}"))
    }

    // While a town loads, the map has no town to zoom. The load starts at
    // once and ends only after this thread lets it, so the actions run in
    // between.
    @Test
    fun `the map does not zoom while a town loads`() = app {
        val map = map()
        val actions = map.createAccessibilityNodeInfo().actionList.filter { it.label != null }
        assertEquals(
            listOf(
                "Zoom in", "Zoom out", "Fit town", "Read what is in the middle", "Look left", "Look right", "Look up",
                "Look down"),
            actions.map { it.label })
        session.load(Source.Resume)
        assertTrue(session.loading)
        for (action in actions) {
            assertFalse("${action.label} ran with no town", map.performAccessibilityAction(action.id, null))
        }
        assertNull(session.camera)
        settle()
    }

    // The bars and the map stay on screen under a sheet. TalkBack must not
    // reach them, or a swipe past the end of the sheet lands on the map and
    // its buttons. The sheet says it opened, as the button that opened it
    // is gone. Towns & districts hides the map too, as on iOS.
    @Test
    fun `a sheet keeps TalkBack from the map and the bars under it`() = app {
        assertTrue(heard("Menu"))
        assertTrue(heardMap())
        assertNull(heardSheet())
        click("Map layers")
        for (name in listOf("Menu", "Play", "Map layers", "Roads")) assertFalse("TalkBack reaches $name", heard(name))
        assertFalse("TalkBack reaches the map", heardMap())
        assertEquals("Map layers", heardSheet())
        model.sheets.close()
        settle()
        assertTrue(heard("Menu"))
        assertTrue(heardMap())
        openAreas(model)
        settle()
        assertFalse("TalkBack reaches the map under Towns & districts", heardMap())
        session.stopDrawing()
        settle()
        assertTrue(heardMap())
    }

    // A sheet that opens in place of another takes the same place on
    // screen, and the button that opened it is gone. TalkBack hears the
    // change only as a new title, so each such sheet has its own.
    @Test
    fun `a sheet that opens from another says which it is`() = app {
        open(playtest("level-5"))
        step(1000)
        click("Map layers")
        assertEquals("Map layers", heardSheet())
        click("Statistics")
        assertEquals("Town statistics", heardSheet())
        click("Done")
        assertEquals("Map layers", heardSheet())
        showOverview(model.progress, model.sheets)
        settle()
        assertEquals("Town overview", heardSheet())
        scrollTo("City finances")
        click("City finances")
        assertEquals("City finances", heardSheet())
        click("Back")
        assertEquals("Town overview", heardSheet())
        showSettings(model)
        click("Volume & music")
        assertEquals("Volume & music", heardSheet())
        click("Back")
        assertEquals("Settings", heardSheet())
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
private fun Picture.heard(label: String): Boolean = heard {
    it.getOrNull(SemanticsProperties.ContentDescription)?.contains(label) == true ||
        it.getOrNull(SemanticsProperties.Text)?.any { text -> text.text == label } == true
}

// Whether TalkBack reaches the map. The map is a view of its own, which
// Compose hands to TalkBack from the place its tag marks.
// The view that draws the map.
private fun Picture.map(): MapView = activity.window.decorView.allViews().filterIsInstance<MapView>().single()

private fun Picture.heardMap(): Boolean = heard { it.getOrNull(SemanticsProperties.TestTag) == MAP_TAG }

// What TalkBack calls the open sheet it reaches, or null with none.
private fun Picture.heardSheet(): String? = heardNodes().firstNotNullOfOrNull { it.config.getOrNull(SemanticsProperties.PaneTitle) }

private fun Picture.heard(match: (SemanticsConfiguration) -> Boolean): Boolean = heardNodes().any { match(it.config) }

// Every node TalkBack reaches, with each button merged into one node.
internal fun Picture.heardNodes(): List<SemanticsNode> = talkBackWindows().flatMap { root ->
    root.allViews().filterIsInstance<ViewRootForTest>().flatMap { compose ->
        compose.updateSemanticsForTest()
        compose.semanticsOwner.getAllSemanticsNodes(mergingEnabled = true).filterNot { it.unheard() }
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
    // own text, but reads the words and descriptions of what the button
    // holds after it. A button with no name of its own reads what it holds
    // as one row, as iOS combines it.
    val own = plain?.config?.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
    val held = plain?.takeUnless { it.config.isClearingSemantics }?.children.orEmpty().flatMap { it.heldWords() }
    return when {
        acts && name.isEmpty() -> "$where has no label"
        acts && typed == null && own.isNotEmpty() && held.isNotEmpty() -> "$where reads two names"
        (role == Role.Tab || role == Role.RadioButton) && SemanticsProperties.Selected !in config ->
            "$where does not say whether it is selected"
        (role == Role.Switch || role == Role.Checkbox) && SemanticsProperties.ToggleableState !in config ->
            "$where does not say whether it is on"
        else -> null
    }
}

// The words and descriptions of a node and of what it holds, but not of
// what it hides.
private fun SemanticsNode.heldWords(): List<String> =
    config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
        config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() +
        if (config.isClearingSemantics) emptyList() else children.flatMap { it.heldWords() }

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
