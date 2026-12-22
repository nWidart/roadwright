import Foundation

extension FinishedPlan {
    // What the web says beside the plan, with the price.
    var words: String { chips.joined(separator: " · ") }

    // The same plan when a tool of the phone refuses what Rust would build.
    func refused(_ colour: Int) -> FinishedPlan {
        var plan = self
        for i in plan.roads.indices { plan.roads[i].outline = UInt32(colour) }
        for i in plan.slips.indices { plan.slips[i].outline = UInt32(colour) }
        for i in plan.busLanes.indices { plan.busLanes[i].colour = UInt32(colour) }
        return plan
    }
}

extension Session {
    // What the open tool would build, to draw as finished work. Nothing for
    // a tool that takes roads away: those keep the flat colour.
    var plannedWork: FinishedPlan? {
        switch bar {
        case .clipboard: return clipboard.preview?.finished
        case .layout: return layout.preview?.finished
        case .street where roadMode == .parallel: return layout.preview?.finished
        case .street where roadMode == .draw: return (preview?.finished) ?? target?.finished
        case .street where roadMode.ramp: return preview?.finished
        case .street where !roadMode.cutting && roadMode != .removeLane: return roadPlan?.finished
        default: return nil
        }
    }
}
