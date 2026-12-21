package com.playroadwright.game.towns

import com.playroadwright.game.Session
import uniffi.roadwright_native.Game

// Ask the open town something, in turn with the session's queue. Null
// when no town is open or the session has closed.
internal suspend fun <T> Session.read(question: (Game) -> T): T? {
    var answer: T? = null
    enqueue { answer = ask(question) }.join()
    return answer
}

// Whether the open town plays the campaign, with missions and a deck of
// buildings, or has unlimited buildings with missions off. The library
// says which. Null when no town is open.
suspend fun Session.campaign(): Boolean? = read { it.buildingCatalogue().firstOrNull()?.remaining != null }
