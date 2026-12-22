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

// The longest queue, for the overview. Read it once on opening. Only an edit
// by the player takes it away: a home that grows gives a new map too, and must
// not move the rows below the queue while a finger is on its way to them.
struct QueueReview {
    private var advice: QueueAdvice?
    // It goes up with each edit, and only then.
    private var revision: UInt32?
    var unread: Bool { revision == nil }

    mutating func set(_ advice: QueueAdvice?, on map: MapPaths) {
        self.advice = advice
        revision = map.snapshot.revision
    }

    func current(on map: MapPaths?) -> QueueAdvice? { map?.snapshot.revision == revision ? advice : nil }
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

extension MapLayer {
    init?(_ reading: ReadingLayer) {
        switch reading {
        case .mood: self = .mood
        case .traffic: self = .flow
        case .usage: self = .usage
        case .access: self = .access
        // No number of the overview leads to the other layers.
        default: return nil
        }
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
        guard !Task.isCancelled, canGuide(on: survey) else { return false }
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

    // The town must be the one that the player looked at, with no tool open.
    private func canGuide(on survey: MapPaths) -> Bool {
        !loading && survey === map && (bar == .menu || bar == .play)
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
            case .resident:
                guard await showResident() else { return false }
                makeRoom(compactHeight)
            default: break
            }
        case .people(let x, let y):
            guard guide(.inspect(x: x, y: y), on: survey) else { return false }
            open(people: true, compactHeight: compactHeight)
        case .follow(let id):
            guard guide(.resident(id: id), on: survey) else { return false }
            guard await showResident() else { return false }
            if !inspector.following { toggleFollowing() }
        case .runFast:
            guard canGuide(on: survey) else { return false }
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

    private func showResident() async -> Bool {
        let request = inspector.request
        await waitForInput()
        guard !Task.isCancelled, inspector.request == request, let status,
            let point = inspector.detail?.position(in: status, blend: 1) else { return false }
        focusInspection(point)
        return true
    }

    // Leave half the expanded inspector's width or height clear, in screen points.
    private func makeRoom(_ compactHeight: Bool) {
        guard var view = camera else { return }
        if compactHeight { view.x += 160 / view.zoom } else { view.y += 150 / view.zoom }
        camera = view
    }

    func showCongestion(on survey: MapPaths) -> Bool {
        guard canGuide(on: survey) else { return false }
        if bar == .menu { toggleMenu() }
        showLayer(.congestion)
        return true
    }

    // Show where a number of the overview comes from, or hide it again.
    func show(_ vital: TownVital, on survey: MapPaths) -> Bool {
        guard canGuide(on: survey), let layer = MapLayer(vital.layer) else { return false }
        if bar == .menu { toggleMenu() }
        showLayer(overlay?.layer == layer ? nil : layer)
        return true
    }

    @discardableResult
    func guide(_ step: NextStep, on survey: MapPaths) -> Bool {
        guard canGuide(on: survey) else { return false }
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
