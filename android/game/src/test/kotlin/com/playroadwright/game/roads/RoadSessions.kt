package com.playroadwright.game.roads

import com.playroadwright.game.Checking
import com.playroadwright.game.Session
import com.playroadwright.game.Source
import com.playroadwright.game.river
import com.playroadwright.game.settle
import com.playroadwright.game.towns.TownStore
import uniffi.roadwright_native.BuildingTarget
import uniffi.roadwright_native.RoadRemoval

// More of what the Swift road checks read from their session. Here the
// road memory, the street tool and the bulldozer each hold their own.
internal var Session.options: RoadOptions
    get() = roadMemory.options
    set(value) {
        roadMemory.options = value
    }
internal val Session.paired: Boolean get() = (tool as StreetTool).paired
internal val Session.streetHint: String? get() = (tool as? StreetTool)?.hint?.text
internal val Session.removal: RoadRemoval? get() = (tool as? RoadRemovalTool)?.removal
internal val Session.removalPreview: RoadRemoval? get() = (tool as? RoadRemovalTool)?.preview
internal val Session.plotPreview: BuildingTarget? get() = (tool as? RoadRemovalTool)?.plotPreview
internal fun Session.removeSelectedRoad() {
    (tool as? RoadRemovalTool)?.removeSelectedRoad()
}

// An all-tools copy of River crossing, as the Swift checks load it.
internal suspend fun Checking.allTools(session: Session, store: TownStore) {
    val town = store.add(river)
    town.game.unlockTools()
    store.save(town)
    session.load(Source.Open(town.id))
    session.settle()
}
