import Foundation

extension TownProgress {
    // Numbered maps have their own guide on the goal card.
    var numbered: Bool { card != nil && objective == nil }

    // The next step on Hamlet and the scenarios, short enough for the map.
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

extension GoalCard {
    // The web game rewords the first button of the guide while the sketch shows.
    var joined: String {
        for case .preview(_, let joined, _) in guide { return joined }
        return ""
    }

    // The web game shows the crossing in place of the badge.
    var heading: String { crossing.isEmpty ? badge : crossing }

    // Leave the stops of the trip to the sheet. The web hides them too while
    // its card is folded.
    var shortGuide: [GuideItem] {
        guide.filter { if case .stops = $0 { false } else { true } }
    }
}

// The town that the guide on the map was read from. An edit while the clock
// stands still gives a new map at the same tick.
struct GuideMoment: Equatable {
    let map: MapPaths
    let tick: UInt64

    static func == (a: Self, b: Self) -> Bool { a.map === b.map && a.tick == b.tick }
}

// What the player did with the help on the map. A street sketch belongs to
// one survey of the town, so any edit takes it away.
struct GoalHelp {
    enum Street { case offered, missing, shown(SuggestedStreet) }
    // What to do while the sketch shows, for the street tool.
    var joined = ""

    var folded = false
    private var street = Street.offered
    private weak var survey: MapPaths?

    func street(on map: MapPaths?) -> Street {
        guard let map, survey === map else { return .offered }
        return street
    }

    mutating func set(_ street: Street, on map: MapPaths) {
        self.street = street
        survey = map
    }
}

extension Session {
    var visibleReward: LevelUpWindow? {
        bar == .play && !loading ? reward : nil
    }

    var visibleLevel: UInt32? {
        guard bar == .play || bar == .menu, !loading, !sandbox, choices.first?.remaining != nil,
            inspector.request == nil, letters.reading == nil, reward == nil
        else { return nil }
        return status?.level
    }

    // When the guide on the map must read its card again.
    var guideMoment: GuideMoment? {
        guard let map, let status else { return nil }
        // Small towns are quick to read. Follow the worker closely.
        return GuideMoment(map: map, tick: playing ? status.tick / 30 : status.tick)
    }

    var sketchedStreet: SuggestedStreet? {
        guard !loading, case .shown(let street) = goalHelp.street(on: map) else { return nil }
        return street
    }

    // Open the street tool with the sketch in view, as the web game does.
    // The sketch costs nothing and stays out of the undo history.
    @discardableResult
    func sketchStreet(_ joined: String, on survey: MapPaths, in viewport: CGSize) async -> Bool {
        let street = await suggestStreet()
        guard !Task.isCancelled, !loading, survey === map, bar == .menu || bar == .play else { return false }
        guard let street else {
            goalHelp.set(.missing, on: survey)
            return false
        }
        goalHelp.set(.shown(street), on: survey)
        goalHelp.joined = joined
        self.street()
        camera = street.camera(in: viewport)
        saveCamera()
        return true
    }

    func hideStreet() {
        if let map { goalHelp.set(.offered, on: map) }
    }

    func foldGuide(_ folded: Bool) {
        goalHelp.folded = folded
        if folded { hideStreet() }
    }

    // Do what a button on the goal card says. The town can change while the
    // sheet is open, so take the survey that the button was drawn from.
    @discardableResult
    func follow(_ step: GuideStep, on survey: MapPaths, compactHeight: Bool = false) async -> Bool {
        guard !Task.isCancelled else { return false }
        switch step {
        case .step(let next):
            guard guide(next, on: survey) else { return false }
            switch next {
            case .inspect: open(people: false, compactHeight: compactHeight)
            case .resident: return await showResident(following: false, compactHeight: compactHeight)
            default: break
            }
        case .people(let x, let y):
            guard guide(.inspect(x: x, y: y), on: survey) else { return false }
            open(people: true, compactHeight: compactHeight)
        case .follow(let id):
            guard guide(.resident(id: id), on: survey) else { return false }
            return await showResident(following: true, compactHeight: compactHeight)
        case .runFast:
            guard !loading, survey === map, bar == .menu || bar == .play else { return false }
            if bar == .menu { toggleMenu() }
            play(at: .fast)
        case .reviewTraffic:
            // The caller shows the queue. Without one, go to the worst delay.
            let worst = await townProgress()?.delays.first
            guard !Task.isCancelled, showCongestion(on: survey) else { return false }
            if let worst { focusInspection(CGPoint(x: CGFloat(worst.x), y: CGFloat(worst.y))) }
        }
        return true
    }

    private func open(people: Bool, compactHeight: Bool) {
        inspector.expanded = true
        inspector.people = people
        makeRoom(compactHeight)
    }

    private func showResident(following: Bool, compactHeight: Bool) async -> Bool {
        let request = inspector.request
        await waitForInput()
        guard !Task.isCancelled, inspector.request == request, let status,
            let point = inspector.detail?.position(in: status, blend: 1) else { return false }
        focusInspection(point)
        if following {
            if !inspector.following { toggleFollowing() }
        } else {
            makeRoom(compactHeight)
        }
        return true
    }

    // Leave half the expanded inspector's width or height clear, in screen points.
    private func makeRoom(_ compactHeight: Bool) {
        guard var view = camera else { return }
        if compactHeight { view.x += 160 / view.zoom } else { view.y += 150 / view.zoom }
        camera = view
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

extension Session {
    // The junction can be gone by now. Ask for the queue again, then open its
    // lanes, or the place where it was.
    func review(_ queue: QueuePeak, on survey: MapPaths) async -> Bool {
        let first = queue.label.prefix { $0 != "·" }
        let latest = await roadReport()?.queues.first { $0.label.prefix { $0 != "·" } == first }
        guard !Task.isCancelled, let latest else { return false }
        let panel = if let node = latest.node { await junctionPanel(node) } else { JunctionView?.none }
        guard !Task.isCancelled, guide(.locate(x: latest.x, y: latest.y), on: survey) else { return false }
        if let panel {
            junctions()
            junction = JunctionSelection(panel: panel, lanesFirst: true)
        } else {
            showLayer(.flow)
        }
        return true
    }
}

extension Session {
    // Open the tool that the player tapped. Raised roads start with a street.
    func use(_ tool: NewTool) {
        switch tool {
        case .road(let index):
            guard let road = Session.roads.first(where: { $0.index == index }) else { return }
            street(road, paired: road.divided)
        case .layout(let index):
            guard let layout = Session.layouts.first(where: { $0.index == index }) else { return }
            chooseLayout(layout)
        case .raisedRoads: street()
        }
    }
}

extension SuggestedStreet {
    var ends: [CGPoint] {
        [CGPoint(x: CGFloat(fromX), y: CGFloat(fromY)), CGPoint(x: CGFloat(toX), y: CGFloat(toY))]
    }

    // Fit both ends with room around them, at any angle of the 3D map.
    func camera(in viewport: CGSize) -> Camera {
        let room = max(120, min(viewport.width, viewport.height) - 64)
        let zoom = min(1.5, room / CGFloat(max(1, length)))
        return Camera(x: Double((fromX + toX) / 2), y: Double((fromY + toY) / 2), zoom: zoom)
    }
}
