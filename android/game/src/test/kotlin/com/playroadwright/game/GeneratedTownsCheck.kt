package com.playroadwright.game

import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import uniffi.roadwright_native.Game
import uniffi.roadwright_native.openTown

// A made-up map plays by the rules the web game gives it, by every way
// into a town. The save does not hold the choice: the number of the map
// does, as in app/src/towns/file.ts.
class GeneratedTownsCheck {
    @Test
    fun `a made-up map keeps its rules by every way into it`() = checking {
        val store = store("Towns")
        val session = session(store)
        suspend fun rules() = session.ask { it.generatedPlay() }!!
        session.load(Source.New(StartMap.Seed(42u), "Made up"))
        session.settle()
        assertTrue(rules(), "New game")
        val made = session.slots.first()
        val file = store.raw(made.id)

        val relaunched = session(store)
        relaunched.load(Source.Resume)
        relaunched.settle()
        assertTrue(relaunched.ask { it.generatedPlay() }!!, "App relaunch")

        session.load(Source.Import(file))
        session.settle()
        assertTrue(rules(), "Import")
        session.load(Source.Restore(file))
        session.settle()
        assertTrue(rules(), "Cloud restore")
        session.saveCopy("Copy")
        session.settle()
        session.load(Source.Open(session.slots[1].id))
        session.settle()
        assertTrue(rules(), "Copy")
        session.load(Source.Open(made.id))
        session.settle()
        assertTrue(rules(), "Open")

        // The sandbox opens every tool, and that alone turns these rules
        // off. For this seed a sandbox and a campaign get the same land, so
        // this does not tell which of the two ways made the map.
        session.load(Source.Sandbox)
        session.settle()
        assertFalse(rules(), "Sandbox")
        assertEquals(Game(42u).map().terrain, session.map?.snapshot?.terrain)
        session.load(Source.ExitSandbox)
        session.settle()
        assertTrue(rules(), "Back from the sandbox")

        session.load(Source.AllTools("All tools", freeBuild = false))
        session.settle()
        assertFalse(rules(), "All tools")
        val tools = session.slots.first().id
        session.load(Source.Open(made.id))
        session.settle()
        session.load(Source.Open(tools))
        session.settle()
        assertFalse(rules(), "All tools, opened again")
        session.load(Source.Open(made.id))
        session.settle()
        session.load(Source.Unlimited)
        session.settle()
        assertFalse(rules(), "Unlimited buildings")
    }

    // The web makes a map up again until its land can be played on, and so
    // must the phone. No number is known that the web makes up twice, so
    // this holds the land of the rule itself.
    @Test
    fun `a made-up map has the land of the web's`() {
        for (seed in listOf(0u, 42u, 3733755443u, UInt.MAX_VALUE)) {
            val town = Town.create(StartMap.Seed(seed), "Land")
            assertContentEquals(Game.generated(seed).save(), town.game.save(), "Map $seed")
        }
    }

    @Test
    fun `Hamlet and the scenarios keep their own rules`() {
        for (map in ClassicMap.entries) {
            val town = Town.create(StartMap.Classic(map), map.name)
            assertFalse(town.game.generatedPlay(), map.name)
            assertFalse(Town.open(UUID.randomUUID(), town.export()).game.generatedPlay(), map.name)
        }
    }

    // The bytes hold the same town for every reader: the flag is not in
    // them, so the web and iOS take the file as they take their own.
    @Test
    fun `the save does not hold the rules`() {
        val town = Town.create(StartMap.Seed(7u), "Seven")
        val save = town.game.save()
        val people = town.game.advance(0u).people
        val plain = openTown(save, people, town.game.designs(), town.game.boarding())!!
        assertFalse(plain.generatedPlay())
        assertContentEquals(save, plain.save())
        val opened = Town.open(UUID.randomUUID(), town.export())
        assertTrue(opened.game.generatedPlay())
        assertContentEquals(save, opened.game.save())
    }
}
