package com.playroadwright.game.areas

import com.playroadwright.game.Source
import com.playroadwright.game.checking
import com.playroadwright.game.map.Point
import com.playroadwright.game.river
import com.playroadwright.game.session
import com.playroadwright.game.settle
import com.playroadwright.game.towns.Camera
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

// The planner as the screen uses it: it keeps the clock still, saves a
// draft in the queue, shows Rust's refusal and goes back a step at a time.
class AreaPlannerCheck {
    @Test
    fun plannerSavesDraftsAndStopsTheClock() = checking {
        val store = store("Planner")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        session.playing = true
        val planner = session.planAreas()
        assertFalse(session.playing)
        session.settle()
        val report = assertNotNull(planner.report)
        assertNull(planner.selection)

        val town = AreaDraft(report, parent = 0)
        town.brush = AreaDraft.Brush.BOX
        town.begin(Point(0.0, 0.0))
        town.move(Point(60.0, 30.0))
        town.finish()
        planner.draft = town
        planner.apply()
        assertTrue(planner.applying && !session.canUndo)
        session.settle()
        assertFalse(planner.applying)
        assertNull(planner.draft)
        assertEquals("Town 1", planner.selection?.name)
        assertEquals(1, planner.borders.size)
        assertTrue(session.saved && session.canUndo)

        // Rust refuses a second town of the same name.
        val twin = AreaDraft(planner.report!!, parent = 0)
        twin.begin(Point(500.0, 500.0))
        twin.finish()
        twin.area = twin.area.copy(name = "town 1")
        planner.draft = twin
        planner.apply()
        session.settle()
        assertTrue(planner.problem!!.contains("already in use"))
        assertEquals(1, planner.report!!.areas.size)
        assertTrue(planner.draft === twin)

        // Back drops the draft, then leaves, and the clock goes on.
        assertTrue(session.back())
        assertNull(planner.draft)
        assertTrue(session.back())
        assertNull(session.tool)
        assertTrue(session.playing)
        session.playing = false
    }

    @Test
    fun fitFramesAnAreaOrTheRoads() = checking {
        val store = store("Fit")
        store.add(river)
        val session = session(store)
        session.load(Source.Resume)
        session.settle()
        val planner = session.planAreas()
        session.settle()
        planner.width = 400.0
        planner.height = 800.0
        planner.fit()
        val roads = assertNotNull(planner.camera)
        val town = AreaDraft(planner.report!!, parent = 0)
        town.brush = AreaDraft.Brush.BOX
        town.begin(Point(0.0, 0.0))
        town.finish()
        planner.draft = town
        planner.apply()
        session.settle()
        planner.fit(only = planner.selected)
        // One cell of 25 m with 140 points of room on each axis.
        assertEquals(Camera(12.5, 12.5, 2.0), planner.camera)
        assertTrue(roads.zoom < 2.0)
        session.stopDrawing()
    }

    // A market this game does not know is an error, as on iOS, so a save
    // cannot quietly turn it into local shops.
    @Test
    fun anUnknownMarketDoesNotRead() {
        val area = """{"id": 1, "parent": 0, "name": "Millbrook", "cells": [[0, 0]]"""
        assertEquals(AreaMarket.LOCAL, AreaReport.decode("""{"areas": [$area}]}""").areas.single().market)
        assertEquals(AreaMarket.TOOLS, AreaReport.decode("""{"areas": [$area, "market": 3}]}""").areas.single().market)
        assertFailsWith<IllegalArgumentException> { AreaReport.decode("""{"areas": [$area, "market": 4}]}""") }
    }
}
