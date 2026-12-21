package com.playroadwright.game.roads

import com.playroadwright.game.Source
import com.playroadwright.game.buildings.BuildingTool
import com.playroadwright.game.buildings.buildings
import com.playroadwright.game.checking
import com.playroadwright.game.map.Point
import com.playroadwright.game.map.Stroke
import com.playroadwright.game.river
import com.playroadwright.game.session
import com.playroadwright.game.settle
import com.playroadwright.game.start
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// Not in the Swift checks, whose session holds the road options and the
// views hold the catalogue's tab: what the road tools keep while the
// player moves between them, and what Done forgets.
class RoadMemoryCheck {
    @Test
    fun `The bulldozer keeps the road options until Done`() = checking {
        val session = session(store("Options"))
        session.load(Source.Import(river))
        session.settle()
        session.street()
        session.settle()
        session.options = session.options.copy(assisted = false, smoothTaps = false, shortTurn = true)
        session.touch(Stroke(Point(130.0, 400.0), 1.05), ended = true)
        session.touch(Stroke(Point(370.0, 400.0), 1.05), ended = true)
        session.settle()
        assertTrue(session.options.continuing)
        session.removeRoads()
        session.settle()
        session.street()
        session.settle()
        val kept = session.options
        assertTrue(!kept.assisted && !kept.smoothTaps && kept.shortTurn)
        assertTrue(!kept.continuing && session.start == null)
        // Done forgets them at once, from the bulldozer too, as iOS does
        // when a tool closes: the road options sheet shows them afresh.
        session.removeRoads()
        session.settle()
        session.stopDrawing()
        session.settle()
        assertEquals(RoadOptions(), session.options)
        session.street()
        session.settle()
        assertEquals(RoadOptions(), session.options)
    }

    @Test
    fun `Done on another tool forgets the road options`() = checking {
        val session = session(store("Other tool"))
        session.load(Source.Import(river))
        session.settle()
        session.street()
        session.settle()
        session.options = session.options.copy(assisted = false)
        session.buildings(BuildingTool.Mode.Move)
        session.settle()
        assertTrue(!session.options.assisted)
        session.stopDrawing()
        session.settle()
        assertEquals(RoadOptions(), session.options)
    }

    @Test
    fun `The road catalogue keeps its tab and divided highway choice`() = checking {
        val store = store("Tabs")
        val session = session(store)
        allTools(session, store)
        val memory = session.roadMemory
        assertTrue(session.roadCatalogueGroup() == 0 && memory.bothWays)
        val oneWay = StreetTool.roads.first { it.oneWay && it.level <= 1u }
        session.street(oneWay)
        session.removeRoads()
        session.settle()
        // The tab of the last road, after bulldozing.
        assertEquals(1, session.roadCatalogueGroup())
        memory.group = 2
        memory.bothWays = false
        session.stopDrawing()
        assertTrue(session.roadCatalogueGroup() == 2 && !memory.bothWays)
        // A tab with no road the town can build yet opens on Streets.
        val small = session(store("Level one"))
        small.load(Source.Import(river))
        small.settle()
        small.roadMemory.group = 2
        assertEquals(0, small.roadCatalogueGroup())
    }
}
