package com.playroadwright.game

import com.playroadwright.game.towns.ClassicMap
import com.playroadwright.game.towns.Slot
import com.playroadwright.game.towns.StartMap
import com.playroadwright.game.towns.Town
import com.playroadwright.game.towns.TownFacts
import com.playroadwright.game.towns.TownStore
import com.playroadwright.game.towns.suggestedName
import com.playroadwright.game.towns.text
import java.io.RandomAccessFile
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

// Ports ios/TownsCheck.swift.
class TownsCheck {
    // The list of towns shows who lives in a town and the size of its file,
    // even when the town would not open.
    @Test
    fun `a saved town tells its people and its size`() = checking {
        val store = store("Facts")
        val session = session(store)
        session.load(Source.Import(river))
        session.settle()
        val slot = session.slots.single()
        val file = store.directory.resolve("${slot.file.text}.json")
        assertEquals(TownFacts(session.status!!.people, file.length()), session.facts(slot))
        assertEquals(file.length(), session.size(slot))
        file.writeText("{}")
        assertEquals(TownFacts(null, 2), session.facts(slot))
        // A town can grow larger than a file that the app imports. This list
        // does not read it, and the last one would not even fit in memory.
        for (size in listOf(TownStore.IMPORT_LIMIT + 1L, TownStore.LIMIT.toLong(), 3L shl 30)) {
            RandomAccessFile(file, "rw").use { it.setLength(size) }
            assertEquals(TownFacts(null, size, read = false), session.facts(slot))
            assertEquals("", session.facts(slot)?.notes?.people)
        }
        file.delete()
        assertNull(session.facts(slot))
        assertNull(session.size(slot))
    }

    // Its game closes again at once, so all of it must be there by then.
    @Test
    fun `the map for the picture of a saved town has its scenery`() = checking {
        val store = store("Picture")
        store.add(river)
        val scenery = store.look(store.slots().first())!!.first.scenery
        assertTrue(scenery.ready)
        assertTrue(scenery.country.isNotEmpty() && scenery.roadside.isNotEmpty() && scenery.trees.isNotEmpty())
        assertTrue(scenery.details!!.shelters.isEmpty())
    }

    @Test
    fun checkTowns() = checking {
        assertEquals(StartMap.Seed(0u), StartMap.fromSeedText(" 0 "))
        assertEquals(StartMap.Seed(UInt.MAX_VALUE), StartMap.fromSeedText("4294967295"))
        for (bad in listOf("", "-1", "+1", "3.14", "1a", "4294967296")) {
            assertNull(StartMap.fromSeedText(bad))
        }

        // Not in the Swift check, where a string is cut by whole characters:
        // a name that is too long never ends in half a flag or half a family.
        val flag = "a".repeat(41) + "🇧🇪"
        assertEquals("a".repeat(41) + " copy", emptyList<Slot>().suggestedName(flag, copy = true))
        val family = "a".repeat(40) + "👨‍👩‍👧"
        assertEquals(Town.NAME_LIMIT, family.length)
        assertEquals(family, emptyList<Slot>().suggestedName(family))
        assertEquals("a".repeat(40) + " 2", listOf(Slot(UUID.randomUUID(), family)).suggestedName(family))

        // A pre-library index has no map details. Its files must survive new games.
        val store = TownStore(root)
        val old = UUID.randomUUID()
        val index = root.resolve("towns.json")
        val path = root.resolve("${old.text}.json")
        path.writeBytes(river)
        index.writeText("""[{"id":"${old.text}","title":"Old town","created":100}]""")
        val session = session(store)
        session.load(Source.Resume)
        session.waitForInput()
        assertTrue(session.slots.firstOrNull()?.title == "Old town" && session.map != null)
        val starts = listOf(
            StartMap.Seed(0u), StartMap.Seed(UInt.MAX_VALUE), StartMap.Classic(ClassicMap.HAMLET),
            StartMap.Classic(ClassicMap.RIVER), StartMap.Classic(ClassicMap.FREIGHT), StartMap.Classic(ClassicMap.PEAK),
        )
        for ((i, start) in starts.withIndex()) {
            session.load(Source.New(start, "  École $i  "))
            session.waitForInput()
            assertTrue(session.error == null && session.slots.size == i + 2)
            val slot = session.slots[0]
            assertTrue(slot.title == "École $i" && slot.mapTitle == start.title)
            assertTrue(session.camera == null && !session.canUndo && session.saved)
            val resumed = store.resume()!!
            assertTrue(resumed.id == slot.id && resumed.name == slot.title)
            session.export(slot.id)
            session.waitForInput()
            output(".$i.json").writeBytes(session.document!!)
        }
        val previous = session.slots[0]
        // Not in the Swift check: the index is laid out as iOS writes it, with
        // capitals, seconds since 2001 and nothing for an empty field.
        val entries = Json.parseToJsonElement(index.readText()).jsonArray.map { it.jsonObject }
        assertEquals(setOf("id", "title", "created", "mapTitle"), entries.first().keys)
        assertEquals(JsonPrimitive(previous.id.text), entries.first()["id"])
        val age = System.currentTimeMillis() / 1000.0 - 978_307_200 - entries.first().getValue("created").jsonPrimitive.double
        assertTrue(age >= 0 && age < 60)
        assertEquals(setOf("id", "title", "created"), entries.last().keys)
        assertEquals(100.0, entries.last().getValue("created").jsonPrimitive.double)
        assertTrue(root.resolve("${previous.id.text}.json").exists())
        session.load(Source.New(StartMap.Classic(ClassicMap.PEAK), "   "))
        session.waitForInput()
        assertEquals("Morning peak", session.slots[0].title)
        session.load(Source.New(StartMap.Classic(ClassicMap.PEAK), ""))
        session.waitForInput()
        assertEquals("Morning peak 2", session.slots[0].title)
        assertEquals(starts.size + 3, session.slots.map { it.id }.toSet().size)
        assertContentEquals(river, store.raw(old))
        session.load(Source.Open(previous.id))
        session.waitForInput()
        assertEquals(previous.id, session.slots.firstOrNull()?.id)
        val ids = session.slots.map { it.id }
        val before = store.resume()!!.game.save()
        session.rename("  West / End  ")
        session.waitForInput()
        val renamed = store.resume()!!
        assertEquals("West / End", renamed.name)
        assertContentEquals(before, renamed.game.save())
        assertTrue(session.slots.map { it.id } == ids && session.slots.firstOrNull()?.filename == "West _ End")
        assertEquals(previous.created, session.slots.firstOrNull()?.created)
        session.export(previous.id)
        session.waitForInput()
        val exported = Town.open(UUID.randomUUID(), session.document!!)
        assertEquals(renamed.name, exported.name)
        assertContentEquals(before, exported.game.save())
        session.load(Source.New(StartMap.Classic(ClassicMap.HAMLET), "🚘".repeat(25)))
        session.waitForInput()
        assertTrue(session.error != null && session.slots.map { it.id } == ids)
        session.error = null
        val damaged = "damaged".encodeToByteArray()
        path.writeBytes(damaged)
        session.load(Source.Import(path.readBytes()))
        session.waitForInput()
        assertTrue(session.error != null && session.slots.map { it.id } == ids)
        session.error = null
        session.load(Source.Open(old))
        session.waitForInput()
        assertTrue(session.error != null && session.slots.map { it.id } == ids)
        assertEquals(previous.id, store.resume()?.id)
        session.export(old)
        session.waitForInput()
        assertContentEquals(damaged, session.document)
        // Even when launch fails, export must return the original file.
        path.writeBytes(river)
        store.open(old)
        path.writeBytes(damaged)
        val recovery = session(store)
        recovery.load(Source.Resume)
        recovery.waitForInput()
        assertTrue(recovery.map == null && recovery.slots.firstOrNull()?.id == old)
        recovery.export(old)
        recovery.waitForInput()
        assertContentEquals(damaged, recovery.document)
        recovery.load(Source.New(StartMap.Seed(42u), ""))
        recovery.waitForInput()
        assertTrue(recovery.slots[0].title == "Map 42" && recovery.map != null)
        assertContentEquals(damaged, store.raw(old))

        val transfer = root.resolve("West End.json")
        transfer.writeBytes(exported.export())
        val prior = recovery.slots.map { it.id }
        recovery.load(Source.Import(transfer.readBytes()))
        recovery.waitForInput()
        val imported = store.resume()!!
        assertTrue(imported.id != previous.id && imported.name == "West / End")
        assertContentEquals(before, imported.game.save())
        assertEquals("Morning peak", recovery.slots[0].mapTitle)
        assertEquals(prior, recovery.slots.drop(1).map { it.id })

        // Not in the Swift check: a first launch opens the starter town.
        val fresh = Session(store("Fresh"), this, example = { river })
        fresh.load(Source.Resume)
        fresh.settle()
        assertTrue(fresh.slots.single().title == "River crossing" && fresh.status?.budget == 3000)
        assertNotNull(fresh.camera)
    }
}
