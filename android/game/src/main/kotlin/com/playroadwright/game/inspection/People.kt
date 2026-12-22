package com.playroadwright.game.inspection

import kotlinx.coroutines.CompletableDeferred
import uniffi.roadwright_native.BusReach
import uniffi.roadwright_native.PersonNotes

// A resident or a worker in the list of a building, with the words of the
// web panel.
class PersonRow(val person: BuildingReport.Person, val notes: PersonNotes)

// The people of one building in the order of their rows. Rust lists those
// worst off first. That order stays while the player looks at the building,
// also when they go to one of its people and back, so that no row moves
// under a finger. New people come last.
data class PeopleOrder(val building: String = "", val ids: List<String> = emptyList()) {
    fun next(building: String, people: List<String>): PeopleOrder {
        if (building != this.building) return PeopleOrder(building, people)
        val kept = ids.filter(people.toSet()::contains)
        return PeopleOrder(building, kept + (people - kept.toSet()))
    }
}

internal fun InspectionDetail.people(order: PeopleOrder): List<PersonRow> {
    val people = building?.people.orEmpty().associateBy { it.id }
    val notes = frame.building?.people.orEmpty().associateBy { it.id }
    return order.ids.mapNotNull { id -> PersonRow(people[id] ?: return@mapNotNull null, notes[id] ?: return@mapNotNull null) }
}

// How the people of a building can commute by bus and how they commute
// now, or null when nobody commutes. It checks every worker in town, so
// ask only while the map shows bus demand. It takes its turn in the queue,
// which also reports a failure. Then the answer is null.
suspend fun Inspection.busReach(building: BuildingReport): BusReach? {
    val answer = CompletableDeferred<BusReach?>()
    session.enqueueAside {
        answer.complete(session.ask { it.busReach(building.point.x.toFloat(), building.point.y.toFloat()) })
    }.invokeOnCompletion { answer.complete(null) }
    return answer.await()
}
