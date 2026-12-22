import Foundation
import QuartzCore

func checkTrafficRefresh() {
    func check(_ screen: Int, _ expected: Float, lowPower: Bool = false,
        thermal: ProcessInfo.ThermalState = .nominal)
    {
        let range = TrafficRefresh.range(maximum: screen, lowPower: lowPower, thermal: thermal)
        precondition(range.maximum == expected && range.preferred == expected)
        precondition(range.minimum == min(30, expected))
    }
    check(60, 60)
    check(120, 120)
    check(144, 120)
    check(0, 60)
    check(24, 24)
    check(120, 60, lowPower: true)
    check(120, 60, thermal: .serious)
    check(120, 60, thermal: .critical)
}
