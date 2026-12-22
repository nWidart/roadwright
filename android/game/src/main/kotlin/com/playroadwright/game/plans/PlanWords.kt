package com.playroadwright.game.plans

import uniffi.roadwright_native.FinishedPlan

// What the web says beside a plan, with its price or how to fix it.
val FinishedPlan.words: String get() = chips.joinToString(" · ")
