package com.playroadwright

import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.TextLayoutResult
import com.playroadwright.game.AreaPlanner
import com.playroadwright.game.BuildingTool.Mode
import com.playroadwright.game.BusTool
import com.playroadwright.game.Camera
import com.playroadwright.game.CommuteFeedback
import com.playroadwright.game.Inspection
import com.playroadwright.game.LayoutTool
import com.playroadwright.game.LetterMark
import com.playroadwright.game.MapLayer
import com.playroadwright.game.Point
import com.playroadwright.game.RampMode
import com.playroadwright.game.RoadEditMode
import com.playroadwright.game.Source
import com.playroadwright.game.StreetTool
import com.playroadwright.game.Stroke
import com.playroadwright.game.Town
import com.playroadwright.game.TownStore
import com.playroadwright.game.Transit.Page
import com.playroadwright.game.Transit.Request
import com.playroadwright.game.beginRamp
import com.playroadwright.game.buildings
import com.playroadwright.game.buses
import com.playroadwright.game.chooseLayout
import com.playroadwright.game.copyWithUnlimitedBuildings
import com.playroadwright.game.editRoads
import com.playroadwright.game.nextLetter
import com.playroadwright.game.openClipboard
import com.playroadwright.game.readMark
import com.playroadwright.game.removeRoads
import com.playroadwright.game.street
import java.io.File
import java.nio.file.Files
import java.util.UUID
import org.json.JSONObject
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.robolectric.annotation.Config
import uniffi.roadwright_native.CommuteSample
import uniffi.roadwright_native.InspectionRequest
import uniffi.roadwright_native.StreetShape

// Every sheet, panel, card and bar at the largest font Android offers,
// 200%, on the default phone, and some on a narrow phone at the largest
// display size. Text must never be cut off or overlap, and every control
// must stay in reach. The pictures show that; assertWhole and
// assertOnScreen check it without eyes for the texts and controls most
// likely to break. Points on the map are in metres.
@Config(fontScale = 2f)
class LargeFontPictures : Pictures() {
    @Before fun homes() {
        catalogueTab = 0
    }

    // The menu, settings and the town library.

    @Test fun menu() = picture("menu-largest-font") { click("Menu") }

    @Test fun settings() = picture("settings-largest-font") {
        click("Menu")
        click("Settings")
    }

    @Test fun volumes() = picture("sound-volumes-largest-font") {
        showSettings(model)
        settle()
        scrollTo("Volume & music")
        click("Volume & music")
    }

    @Test fun towns() = picture("towns-largest-font") { showTowns(model) }

    @Test fun townsCopy() = picture("towns-copy-largest-font") {
        showTowns(model)
        scrollTo("Save a copy")
        click("Save a copy")
        click("Save copy")
    }

    @Test fun townsRename() = picture("towns-rename-largest-font") {
        showTowns(model)
        click("Rename town")
    }


    @Test fun townsExport() = picture("towns-export-largest-font") {
        showTowns(model)
        click("Export River crossing")
    }

    @Test fun townsDelete() = picture("towns-delete-largest-font") {
        session.saveCopy("Old plan")
        showTowns(model)
        scrollTo("Delete Old plan from this device")
        click("Delete Old plan from this device")
    }

    @Test fun newGame() = picture("new-game-largest-font") {
        showTowns(model)
        scrollTo("New game")
        click("New game")
    }

    @Test fun practice() = picture("practice-largest-font") {
        click("Menu")
        click("All-tools copy")
    }

    @Test fun sandboxAsk() = picture("sandbox-ask-largest-font") {
        click("Menu")
        scrollTo("Start sandbox")
        click("Start sandbox")
    }

    @Test fun sandbox() = picture("sandbox-largest-font") {
        session.load(Source.Sandbox)
        settle()
        click("Menu")
    }

    // The cloud pages.

    @Test fun cloudTowns() = picture("cloud-towns-largest-font") {
        signIn()
        showTowns(model)
    }

    @Test fun cloudSaves() = picture("cloud-saves-largest-font") {
        signIn(CloudPictureServer.backups)
        showTowns(model, TownPage.CLOUD)
    }

    @Test fun cloudSavesEmpty() = picture("cloud-saves-empty-largest-font") {
        signIn()
        showTowns(model, TownPage.CLOUD)
    }

    // The address reads whole, with Sign out below it.
    @Test fun cloudSignOut() = picture("cloud-sign-out-largest-font") {
        signIn()
        showSettings(model)
        settle()
        scrollTo("Sign out")
        assertWhole("player@example.com")
        click("Sign out")
    }

    // Signed out, the towns offer the way in. Nothing personal shows.
    @Test fun cloudSignIn() = picture("cloud-sign-in-largest-font") {
        showTowns(model)
        scrollTo("Sign in with Google")
    }

    // The catalogues.

    @Test fun roadsStreets() = picture("roads-streets-largest-font") { click("Roads") }

    // The largest display size too leaves a phone about 316 points wide,
    // and its system font is wider than Roboto, so 300 stands in. Every
    // tab name still fits, shrunk.
    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun roadsLargestDisplay() = picture("roads-largest-display-largest-font") {
        click("Roads")
        for (tab in listOf("Streets", "One-way", "Highways", "Tools", "Layouts")) assertWhole(tab)
        for (mode in listOf("Draw", "Upgrade", "Reshape", "Grid", "Parallel")) assertWhole(mode)
    }

    // The play bar on the same narrow phone: the tools share their row,
    // and every name fits, shrunk.
    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun barLargestDisplay() = picture("bar-largest-display-largest-font") {
        for (name in listOf("Roads", "Buildings", "Junctions", "Transport", "Layers")) {
            assertWhole(name)
            assertOnScreen(name)
        }
    }

    // A town sheet's title on the same narrow phone: whole, and clear of
    // the way back at the start.
    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun practiceLargestDisplay() = picture("practice-largest-display-largest-font") {
        click("Menu")
        click("All-tools copy")
        assertTitleClear("All-tools copy", "Cancel")
    }

    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun newGameLargestDisplay() = picture("new-game-largest-display-largest-font") {
        showTowns(model)
        scrollTo("New game")
        click("New game")
        assertTitleClear("New game", "Towns")
    }

    // The highway links wrap their words on the same narrow phone.
    @Test
    @Config(qualifiers = "w300dp-h703dp-port-xxhdpi")
    fun roadsHighwaysLargestDisplay() = picture("roads-highways-largest-display-largest-font") {
        allTools()
        click("Roads")
        click("Highways")
        for (link in listOf("Add exit", "Leave highway", "Add entrance", "Join highway", "Interchanges", "Place a layout")) {
            assertWhole(link)
        }
    }

    @Test fun roadsOneWay() = picture("roads-one-way-largest-font") {
        allTools()
        click("Roads")
        click("One-way")
    }

    @Test fun roadsHighways() = picture("roads-highways-largest-font") {
        allTools()
        click("Roads")
        click("Highways")
    }

    @Test fun roadsLayouts() = picture("layouts-roundabouts-largest-font") {
        click("Roads")
        click("Layouts")
    }

    @Test fun layoutsInterchanges() = picture("layouts-interchanges-largest-font") {
        click("Roads")
        click("Layouts")
        click("Interchanges")
    }

    @Test fun roadModeGrid() = picture("road-mode-grid-largest-font") {
        allTools()
        click("Roads")
        click("Grid")
    }

    @Test fun buildingsDeck() = picture("buildings-deck-largest-font") { click("Buildings") }

    @Test fun buildingsShops() = picture("buildings-shops-largest-font") {
        unlimited()
        click("Small home")
        click("Shops")
    }

    // The tools' bars and the lines above them.

    @Test fun street() = picture("street-continue-largest-font") {
        session.street()
        tap(Point(130.0, 400.0))
        tap(Point(370.0, 400.0))
    }

    @Test fun oneWay() = picture("one-way-largest-font") {
        allTools()
        session.camera = Camera(550.0, 680.0, 2.0)
        session.street(StreetTool.roads[3])
        tap(Point(470.0, 680.0))
        aim(Point(630.0, 680.0))
    }

    @Test fun highway() = picture("highway-both-ways-largest-font") {
        allTools()
        session.camera = Camera(260.0, 680.0, 1.6)
        session.street(StreetTool.roads[11], paired = true)
        tap(Point(150.0, 680.0))
        aim(Point(350.0, 660.0))
    }

    @Test fun layout() = picture("layout-roundabout-largest-font") {
        session.camera = Camera(150.0, 260.0, 2.0)
        session.chooseLayout(LayoutTool.choices[1])
        tap(Point(130.0, 230.0))
    }

    @Test fun layoutRefused() = picture("layout-refused-largest-font") {
        session.camera = Camera(250.0, 400.0, 2.0)
        session.chooseLayout(LayoutTool.choices[0])
        tap(Point(250.0, 400.0))
    }

    @Test fun ramp() = picture("ramp-exit-largest-font") {
        highways()
        session.camera = Camera(470.0, 710.0, 2.0)
        session.beginRamp(RampMode.EXIT)
        tap(Point(400.0, 680.0))
        tap(Point(520.0, 740.0))
    }

    @Test fun bulldoze() = picture("bulldoze-selected-largest-font") {
        bridge()
        session.removeRoads()
        tap(Point(250.0, 400.0))
    }

    @Test fun roadUpgrade() = picture("road-upgrade-largest-font") {
        eastStreet()
        session.editRoads(RoadEditMode.UPGRADE, StreetTool.roads[1])
        aim(Point(600.0, 680.0))
    }

    @Test fun roadGrid() = picture("road-grid-preview-largest-font") {
        allTools()
        session.camera = Camera(560.0, 620.0, 1.4)
        session.editRoads(RoadEditMode.GRID, block = 64)
        tap(Point(470.0, 680.0))
        tap(Point(662.0, 680.0))
        aim(Point(662.0, 560.0))
    }

    @Test fun roadRemoveLaneRefused() = picture("road-remove-lane-refused-largest-font") {
        eastStreet()
        session.editRoads(RoadEditMode.REMOVE_LANE)
        tap(Point(600.0, 685.0))
    }

    @Test fun buildingSite() = picture("buildings-site-largest-font") {
        unlimited()
        touch(Point(350.0, 345.0))
    }

    @Test fun buildingRemove() = picture("buildings-remove-largest-font") {
        unlimited()
        touch(HOME, ended = true)
        click("Small home")
        click("Remove")
        touch(HOME, ended = true)
    }

    @Test fun clipboardPasting() = picture("clipboard-pasting-largest-font") {
        session.load(Source.Unlimited)
        settle()
        session.camera = Camera(220.0, 420.0, 1.1)
        session.openClipboard()
        touch(Stroke(Point(195.0, 590.0), 1.1).moved(Point(10.0, 200.0)))
        click("Copy")
        session.camera = Camera(300.0, 400.0, 0.62)
        settle()
        touch(Stroke(Point(122.0, 400.0), 0.62))
    }

    @Test fun clipboardCutQuestion() = picture("clipboard-cut-question-largest-font") {
        session.camera = Camera(220.0, 420.0, 1.1)
        session.openClipboard()
        touch(Stroke(Point(195.0, 590.0), 1.1).moved(Point(10.0, 200.0)))
        click("Cut")
    }

    // The buses.

    @Test fun busManager() = picture("transport-manager-largest-font") { click("Transport") }

    @Test fun busDraft() = picture("transport-draft-largest-font") { drawLine() }

    @Test fun busDiscard() = picture("transport-discard-largest-font") {
        drawLine()
        session.back()
    }

    @Test fun busStopMenu() = picture("transport-stop-menu-largest-font") {
        drawLine()
        click("Review")
        click("Edit stop 1")
    }

    @Test fun busTimetable() = picture("transport-schedule-largest-font") {
        drawLine()
        click("Review")
        bus.schedule(bus.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(16, 1), listOf(20, 0))))
        settle()
        scrollTo("Return")
    }

    // The periods of the day, each with its buses an hour.
    @Test fun busPeriods() = picture("transport-periods-largest-font") {
        drawLine()
        click("Review")
        bus.schedule(bus.transit.draft!!.copy(periods = listOf(listOf(6, 2), listOf(16, 1), listOf(20, 0))))
        settle()
        scrollTo("Each period runs until the next starts. Set zero buses for time off.")
        for (buses in listOf("2 buses", "1 bus", "0 buses")) assertWhole(buses)
    }

    @Test fun busLine() = picture("transport-line-largest-font") {
        runLine()
        session.buses(Request.Inspect(Page.Line(1u)))
        settle()
    }

    @Test fun busStop() = picture("transport-stop-largest-font") {
        runLine()
        session.buses(Request.Inspect(Page.Stop(bus.transit.stops[0].id)))
        settle()
    }

    @Test fun busPlace() = picture("transport-place-largest-font") {
        click("Transport")
        click("Place a stop")
    }

    // The junction panel.

    @Test fun junctionLights() = picture("junction-lights-largest-font") {
        junction()
        click("Lights")
        click("Traffic lights")
    }

    @Test fun junctionLanes() = picture("junction-lanes-largest-font") {
        junction()
        click("Lanes")
    }

    @Test fun junctionReset() = picture("junction-reset-largest-font") {
        junction()
        click("Stop")
        scrollTo("Reset junction")
        click("Reset junction")
    }

    @Test fun junctionQueue() = picture("junction-queue-largest-font") {
        open(playtest("level-18"))
        step(1800)
        model.progress.daily = null
        showOverview(model.progress, model.sheets, trafficFirst = true)
        Picture.run("the queue to show") { runCatching { find("Open junction") }.isSuccess }
        settle()
    }

    @Test fun junctionPhase() = picture("junction-phase-largest-font") {
        junction()
        click("Lights")
        click("Traffic lights")
        click("Phase 2")
    }

    // Map layers and statistics.

    @Test fun layerPicker() = picture("layers-picker-largest-font") {
        millbrook()
        click("Map layers")
    }

    @Test fun layerKey() = picture("layers-find-next-largest-font") {
        millbrook()
        model.progress.layers.showLayer(MapLayer.ACCESS)
        settle()
        click("Has route")
        click("Find next")
    }

    @Test fun statistics() = picture("statistics-largest-font") {
        millbrook()
        click("Map layers")
        click("Town statistics")
        waitFor("Average trip time")
    }

    @Test fun statisticsReading() = picture("statistics-reading-largest-font") {
        millbrook()
        click("Map layers")
        click("Town statistics")
        waitFor("Average trip time")
        click("6 h")
        // A point on the trip time chart.
        tap(173f, 415f)
    }

    // Town progress.

    @Test fun goals() = picture("progress-goals-largest-font") {
        click("Level 1")
        waitFor("Goals")
    }

    @Test fun overview() = picture("progress-overview-largest-font") {
        click("Menu")
        click("Town overview")
        waitFor("City level 1")
    }

    @Test fun overviewSandbox() = picture("progress-overview-sandbox-largest-font") {
        session.load(Source.Sandbox)
        settle()
        showOverview(model.progress, model.sheets)
        waitFor("Sandbox · Free roads and buses. No earnings or saves. Choose Exit sandbox to return.")
    }

    @Test fun accounts() = picture("progress-accounts-largest-font") { openAccounts() }

    @Test fun accountsHistory() = picture("progress-accounts-history-largest-font") {
        openAccounts()
        scrollTo("History")
    }

    private fun Picture.openAccounts() {
        bridge()
        step(7 * 2400 + 1801)
        model.progress.daily = null
        showOverview(model.progress, model.sheets)
        waitFor("Town accounts")
        scrollTo("Town accounts")
        click("Town accounts")
        waitFor("History")
    }

    @Test fun dayReport() = picture("progress-day-report-largest-font") {
        bridge()
        step(1801)
    }

    @Test fun commutes() = picture("progress-commutes-largest-font") {
        model.progress.commutes = commuters
    }

    @Test fun commuteDetails() = picture("progress-commute-details-largest-font") {
        bridge()
        step(1801)
        model.progress.daily = null
        model.progress.commutes = commuters
        settle()
        click("Road edit · 4 repeat commuters")
        waitFor("Commutes and deliveries")
    }

    @Test fun reward() = picture("progress-reward-largest-font") {
        levelTwo()
        waitFor("Next · …") { it.startsWith("Next · ") }
    }

    @Test fun land() = picture("progress-land-largest-font") {
        levelTwo()
        click("Expand map")
        click("Tile B4")
    }

    // Towns & districts.

    @Test fun areasEmpty() = picture("areas-empty-largest-font") { openPlanner() }

    @Test fun areasDraft() = picture("areas-draft-largest-font") {
        openPlanner()
        paintTown()
    }

    @Test fun areasNameMarket() = picture("areas-name-market-largest-font") {
        openPlanner()
        paintTown()
        click("Name & market")
    }

    @Test fun areasSaved() = picture("areas-saved-largest-font") {
        openPlanner()
        paintTown()
        click("Save")
    }

    @Test fun areasReport() = picture("areas-report-largest-font") {
        openPlanner()
        paintTown()
        click("Save")
        click("Regional report, markets and area statistics")
    }

    // The cards over the map: the inspector and the letters.

    @Test fun inspectRoad() = picture("inspect-road-largest-font") {
        bridged()
        pick(250f, 400f)
    }

    // The title and the lanes wrap, and each action reads whole, so the
    // two that remove say what they remove.
    @Test fun inspectRoadActions() = picture("inspect-road-actions-largest-font") { roadActions() }

    // Just under the size the bars stop at, where the card still keeps
    // its layout for normal fonts.
    @Test
    @Config(fontScale = 1.3f)
    fun inspectRoadActionsNearLarge() = picture("inspect-road-actions-130-font") { roadActions() }

    private fun Picture.roadActions() {
        eastStreet()
        inspection.inspect(InspectionRequest.Map(540f, 683f, 8f))
        settle()
        inspection.inspector = inspection.inspector.copy(expanded = true)
        settle()
        val detail = inspection.inspector.detail!!
        val road = detail.frame.road!!
        assertWhole(road.name)
        detail.summary?.let { assertWhole(it) }
        assertWhole("${road.forward} forward · ${road.backward} reverse · ${road.speed}\u00A0km/h")
        for (action in listOf("Add lane", "Remove lane", "Upgrade", "Reshape", "Remove road")) assertWhole(action)
    }

    // On its side the card keeps to the right and scrolls in the room
    // the bar leaves, so the whole bar stays on screen.
    @Test
    @Config(qualifiers = "+land")
    fun inspectRoadActionsLandscape() = picture("inspect-road-actions-landscape-largest-font") {
        eastStreet()
        inspection.inspect(InspectionRequest.Map(540f, 683f, 8f))
        settle()
        inspection.inspector = inspection.inspector.copy(expanded = true)
        settle()
        assertOnScreen("Menu")
    }

    @Test
    @Config(qualifiers = "+land")
    fun inspectResidentLandscape() = picture("inspect-resident-landscape-largest-font") {
        bridged()
        pick(115f, 305f)
        inspection.inspectPerson(inspection.inspector.detail!!.building!!.people.first().id)
        settle()
        assertOnScreen("Menu")
    }

    @Test fun inspectHome() = picture("inspect-home-largest-font") {
        bridged()
        pick(115f, 305f)
        inspection.inspector = inspection.inspector.copy(expanded = true)
        settle()
    }

    // The name and what the resident does read whole, and Follow sits
    // below them.
    @Test fun inspectResident() = picture("inspect-resident-largest-font") {
        resident()
        val detail = inspection.inspector.detail!!
        assertTrue(find("Follow").second.boundsInRoot.top > find(detail.title).second.boundsInRoot.bottom)
    }

    @Test
    @Config(fontScale = 1.3f)
    fun inspectResidentNearLarge() = picture("inspect-resident-130-font") { resident() }

    private fun Picture.resident() {
        bridged()
        pick(115f, 305f)
        inspection.inspectPerson(inspection.inspector.detail!!.building!!.people.first().id)
        settle()
        val detail = inspection.inspector.detail!!
        assertWhole(detail.title)
        detail.summary?.let { assertWhole(it) }
    }

    @Test fun inspectVehicle() = picture("inspect-vehicle-largest-font") {
        bridged()
        val positions = session.status!!.positions
        val i = (0 until positions.size step 5).first { positions[it + 4] == 0f }
        pick(positions[i], positions[i + 1])
    }

    @Test fun letterCard() = picture("letter-card-largest-font") {
        open(letterTown("full"))
        inspection.nextLetter()
        settle()
    }

    @Test fun letterThanks() = picture("letter-thanks-largest-font") {
        open(letterTown("nearly"))
        step(200)
        session.save()
        session.load(Source.Resume)
        settle()
        inspection.readMark(LetterMark.Heart(inspection.letters.thanks.single()))
        settle()
    }

    @Test
    @Config(qualifiers = "+land")
    fun letterThanksLandscape() = picture("letter-thanks-landscape-largest-font") {
        open(letterTown("nearly"))
        step(200)
        session.save()
        session.load(Source.Resume)
        settle()
        inspection.readMark(LetterMark.Heart(inspection.letters.thanks.single()))
        settle()
    }

    @Test fun overviewLetters() = picture("overview-letters-largest-font") {
        open(letterTown("full"))
        showOverview(model.progress, model.sheets)
        waitFor("${inspection.letters.open.size} letters")
    }

    // Helpers, as the pictures of each feature set their scenes.

    private val Picture.inspection: Inspection get() = model.inspection

    // What shows `label` lies wholly inside its window.
    private fun Picture.assertOnScreen(label: String) {
        val (view, node) = find(label)
        val bounds = node.boundsInRoot
        val inside = bounds.left >= 0f && bounds.top >= 0f && bounds.right <= view.width && bounds.bottom <= view.height
        assertTrue("\"$label\" is off screen", !bounds.isEmpty && inside)
    }

    // A sheet's title reads whole and starts after its way back ends.
    // The menu under a sheet may show the title's words too, so this
    // looks for the heading in the window that shows the way back.
    private fun Picture.assertTitleClear(title: String, back: String) {
        val (view, backNode) = find(back)
        val heading = (view as ViewRootForTest).semanticsOwner.getAllSemanticsNodes(mergingEnabled = false).single {
            SemanticsProperties.Heading in it.config && it.config.getOrNull(SemanticsProperties.Text)?.joinToString() == title
        }
        assertWhole(heading, title)
        val start = heading.boundsInRoot.left
        val end = backNode.boundsInRoot.right
        assertTrue("\"$title\" starts at $start, under \"$back\", which ends at $end", start >= end)
    }

    // What shows `text` lays it all out and shows it at a size one can
    // read: no line past its limit, none ending in dots, none cut at the
    // bottom, no part hidden by what holds it, no line broken but at a
    // space or a hyphen, and no letter under 9 dp after shrinking.
    // Compose's own hasVisualOverflow also counts a short line in a wide
    // box. It does not see text that something else is drawn over.
    private fun Picture.assertWhole(text: String) = assertWhole(find(text).second, text)

    private fun assertWhole(node: SemanticsNode, text: String) {
        val layouts = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!(layouts)
        val layout = layouts.single()
        val cut = layout.multiParagraph.didExceedMaxLines || layout.didOverflowHeight ||
            (0 until layout.lineCount).any(layout::isLineEllipsized)
        assertFalse("\"$text\" is cut off", cut)
        // The bounds are clipped by every parent; the size is not.
        val shown = node.boundsInRoot
        val hidden = shown.width < node.size.width - 1 || shown.height < node.size.height - 1
        assertFalse("\"$text\" is partly hidden by what holds it", hidden)
        for (line in 0 until layout.lineCount - 1) {
            val last = text[layout.getLineEnd(line) - 1]
            val atBreak = (last.isWhitespace() && last != '\u00A0') || last == '-'
            assertTrue("\"$text\" breaks a line inside a word", atBreak)
        }
        val input = layout.layoutInput
        val size = input.style.fontSize
        if (size.isSp) {
            val shownSize = size.value * input.density.fontScale
            assertTrue("\"$text\" shrinks to $shownSize dp", shownSize >= 9f)
        }
    }
    private val Picture.bus: BusTool get() = session.tool as BusTool
    private val Picture.planner: AreaPlanner get() = session.tool as AreaPlanner

    // Drag the open sheet up, slowly, until `label` comes into sight. A
    // lazy list has not made what it has not shown yet.
    private fun Picture.scrollTo(label: String) {
        val screen = activity.resources.configuration
        val x = screen.screenWidthDp / 2f
        repeat(10) {
            if (runCatching { find(label) }.getOrNull()?.second?.boundsInRoot?.isEmpty == false) return
            drag(x, screen.screenHeightDp * 0.75f, x, screen.screenHeightDp * 0.4f, steps = 30)
        }
        error("\"$label\" never came into sight")
    }

    private fun Picture.signIn(backups: List<CloudPictureServer.Backup> = emptyList()) {
        val town = activity.assets.open("River.json").use { it.readBytes() }
        val server = CloudPictureServer(backups, town)
        (activity.application as CloudTestApp).server = server::respond
        model.cloud.signIn(session) { "example" }
        Picture.run("the cloud") { !model.cloud.busy }
        settle()
        assertNotNull(model.cloud.user)
    }

    private fun Picture.allTools(build: Town.() -> Unit = {}) {
        val town = Town.open(UUID.randomUUID(), File(System.getProperty("roadwright.assets"), "River.json").readBytes())
        town.game.unlockTools()
        town.build()
        open(town.export())
    }

    // River crossing with every tool, free roads and a motorway east of
    // the river, as the highway pictures build it.
    private fun Picture.highways() = allTools {
        game.setFreeBuild(true)
        fun road(name: String, ax: Float, ay: Float, bx: Float, by: Float) {
            assertTrue(game.selectRoad(StreetTool.roads.first { it.name == name }.index, false))
            val plan = game.previewStreet(ax, ay, bx, by, 12f, StreetShape.Straight)!!
            assertTrue(plan.note, plan.allowed && game.buildStreet(plan.id))
        }
        road("Motorway", 320f, 680f, 900f, 680f)
        road(StreetTool.roads[0].name, 520f, 740f, 700f, 740f)
    }

    // The street across the river, drawn with two taps.
    private fun Picture.bridge() {
        session.street()
        tap(Point(130.0, 400.0))
        tap(Point(370.0, 400.0))
        session.stopDrawing()
        settle()
    }

    // A street on the empty tiles east of the river, seen from close by.
    private fun Picture.eastStreet() {
        allTools()
        session.camera = Camera(600.0, 680.0, 2.0)
        session.street(StreetTool.roads[0])
        tap(Point(470.0, 680.0))
        tap(Point(750.0, 680.0))
        session.stopDrawing()
        settle()
    }

    // River crossing with its bridge, when the first car has just reached it.
    private fun Picture.bridged() {
        val store = TownStore(Files.createTempDirectory("roadwright").toFile())
        val town = store.add(File(System.getProperty("roadwright.assets"), "River.json").readBytes())
        val road = town.game.previewStreet(130f, 400f, 370f, 400f, 12f, StreetShape.Straight)!!
        assertTrue(town.game.buildStreet(road.id))
        town.game.advance(449u)
        open(town.export())
        store.directory.deleteRecursively()
        session.camera = Camera(215.0, 360.0, 1.6)
    }

    private fun Picture.pick(x: Float, y: Float) {
        inspection.inspect(InspectionRequest.Map(x, y, 16f))
        settle()
        assertNotNull(inspection.inspector.detail)
    }

    private fun Picture.levelTwo() {
        bridge()
        step(6000)
    }

    private fun Picture.unlimited() {
        session.copyWithUnlimitedBuildings()
        settle()
        session.camera = Camera(230.0, 420.0, 1.3)
        settle()
    }

    private fun Picture.drawLine() {
        session.camera = Camera(160.0, 410.0, 1.6)
        click("Transport")
        bus.closePage()
        bus.startLine()
        settle()
        touch(Stroke(Point(130.0, 360.0), 1.6), ended = true)
        touch(Stroke(Point(130.0, 460.0), 1.6), ended = true)
    }

    private fun Picture.runLine() {
        drawLine()
        session.buses(Request.Change(bus.transit.draft!!.service))
        settle()
        step(300)
        session.buses()
        settle()
    }

    // The panel of the west end of the bridge, in the junction tool.
    private fun Picture.junction() {
        bridge()
        session.camera = Camera(180.0, 400.0, 2.5)
        click("Junctions")
        tap(Point(130.0, 400.0))
    }

    private fun Picture.millbrook() {
        open(playtest("level-5"))
        step(1000)
    }

    private fun Picture.openPlanner() {
        click("Menu")
        click("Towns & districts")
        assertNotNull(planner.report)
    }

    private fun Picture.paintTown() {
        click("New town")
        click("Brush size")
        click("Box")
        drag(80f, 260f, 300f, 520f)
    }

    private fun letterTown(name: String): ByteArray {
        val file = File(System.getProperty("roadwright.assets")).resolveSibling("Placed.json.letters")
        return JSONObject(file.readText()).getString(name).encodeToByteArray()
    }

    private fun Picture.tap(point: Point) = touch(Stroke(point, session.camera?.zoom ?: 1.0), ended = true)

    private fun Picture.aim(point: Point) = touch(Stroke(point, session.camera?.zoom ?: 1.0))

    private fun Picture.touch(point: Point, ended: Boolean = false) =
        touch(Stroke(point, session.camera?.zoom ?: 1.0), ended)

    private fun Picture.touch(stroke: Stroke, ended: Boolean = false) {
        session.touch(stroke, ended)
        settle()
    }

    private val commuters = CommuteFeedback.Showing(CommuteSample(count = 4u, before = 42f, after = 31f, faster = 3u))

    private companion object {
        val HOME = Point(150.0, 405.0)
    }
}
