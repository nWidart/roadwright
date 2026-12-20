package com.playroadwright.benchmark

import kotlin.test.Test

// The phone's map benchmark runs these checks before it measures. Run
// them here too, so CI sees a broken rule without a phone.
class MapMeasurementsCheck {
    @Test
    fun fixedInputs() = checkMapMeasurements()
}
