import Foundation

// Keep the reason, not a row number or a position from an earlier tick.
enum MissionGoal: Equatable {
    case placement, trips, challenge, flow, satisfaction
    case waiting(String), penalty(String)

    var showPeople: Bool {
        switch self {
        case .waiting("Trip underway"), .waiting("Waiting for a gap"), .waiting("Waiting for a shift"): true
        default: false
        }
    }
}

extension TownProgress {
    var trafficBlocked: Bool {
        guard let mission, let flow = mission.flow else { return false }
        return flow < mission.targetFlow || (level == 4 && mission.challenge?.done == false)
    }

    func step(for goal: MissionGoal) -> NextStep? {
        guard let mission else { return nil }
        switch goal {
        case .placement:
            return mission.unplacedModel.map { .place(model: $0) }
        case .trips:
            return mission.inactive
        case .waiting(let reason):
            return mission.waiting.first { $0.reason == reason }?.action
        case .penalty(let reason):
            return mission.penalties.first { $0.reason == reason }?.action
        case .satisfaction:
            guard let score = mission.satisfaction, mission.flow == nil || score < mission.targetSatisfaction
            else { return nil }
            return mission.penalties.lazy.compactMap(\.action).first
        case .challenge:
            return mission.challenge?.action
        case .flow:
            guard let flow = mission.flow, flow < mission.targetFlow else { return nil }
            return delays.first.map { .locate(x: $0.x, y: $0.y) }
        }
    }
}

extension Session {
    var visibleReward: LevelReward? {
        bar == .play && !loading ? reward : nil
    }

    var visibleLevel: UInt32? {
        guard bar == .play || bar == .menu, !loading, !sandbox, choices.first?.remaining != nil,
            inspector.request == nil, letters.reading == nil, reward == nil
        else { return nil }
        return status?.level
    }

    // Playback can finish a trip or change the worst junction while the sheet is open.
    func guide(_ goal: MissionGoal, level: UInt32, on survey: MapPaths, compactHeight: Bool = false) async -> Bool {
        guard let town = await townProgress(), !Task.isCancelled, town.level == level,
            let step = town.step(for: goal) else { return false }
        guard guide(step, on: survey) else { return false }
        switch step {
        case .inspect:
            inspector.expanded = true
            inspector.people = goal.showPeople
        case .resident:
            let request = inspector.request
            await waitForInput()
            guard !Task.isCancelled, inspector.request == request, let status,
                let point = inspector.detail?.position(in: status, blend: 1) else { return false }
            focusInspection(point)
            if goal == .challenge && town.level == 1 && town.scenario == "river" {
                if !inspector.following { toggleFollowing() }
                return true
            }
        default: return true
        }
        // Leave half the expanded inspector's width or height clear, in screen points.
        if var view = camera {
            if compactHeight { view.x += 160 / view.zoom } else { view.y += 150 / view.zoom }
            camera = view
        }
        return true
    }

    func showCongestion(on survey: MapPaths) -> Bool {
        guard !loading, map === survey, bar == .play || bar == .menu else { return false }
        if bar == .menu { toggleMenu() }
        showLayer(.congestion)
        return true
    }

    @discardableResult
    func guide(_ step: NextStep, on survey: MapPaths) -> Bool {
        guard !loading, survey === map, bar == .menu || bar == .play else { return false }
        if case .place(let model) = step, !choices.contains(where: { $0.model == model && $0.available }) {
            return false
        }
        if bar == .menu { toggleMenu() }
        switch step {
        case .road: street()
        case .place(let model): buildings(.place(model))
        case .access: showLayer(.access)
        case .logistics: showLayer(.logistics)
        case .inspect(let x, let y):
            focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
            inspect(.map(x: x, y: y, reach: 1))
        case .resident(let id): inspect(.entity(id: id))
        case .locate(let x, let y): focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
        case .run, .wait: play(at: speed)
        }
        return true
    }
}

extension TownProgress {
    var mapHint: String? {
        guard let mission, let objective else { return nil }
        if level == 1, objective.action == .run, let goal = mission.challenge, !goal.done, !goal.tally.isEmpty {
            let arrived = scenario == "river" ? " arrived" : ""
            return "\(objective.hint) · \(goal.tally)\(arrived)"
        }
        if objective.action == .run, mission.unplaced == 0, mission.completed < mission.total {
            return "\(objective.hint) · \(mission.completed)/\(mission.total) buildings"
        }
        if case .place = objective.action {
            return "\(objective.hint) · \(mission.total - mission.unplaced)/\(mission.total) placed"
        }
        return objective.hint
    }
}
