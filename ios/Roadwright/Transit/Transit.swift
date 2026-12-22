import Foundation

private func decode<T: Decodable>(_ text: String) throws -> T {
    try JSONDecoder().decode(T.self, from: Data(text.utf8))
}

struct BusLine: Decodable, Identifiable {
    struct Vehicle: Decodable {
        let load: Int
        let pos: CGPoint
    }
    let id: UInt32
    let name: String
    let colour: Int?
    let paused, broken: Bool
    let stops: [CGPoint]
    let buses: [Vehicle]
    let waiting: [Int]
    let seats, boarded, completed, missed: Int
    let periods: [[Int]]
    let interval: UInt32

    // A place in the eight colours of a line.
    var tint: Int { (colour ?? Int(id) - 1) % 8 }
    var fleet: Int { paused ? 0 : buses.count }
    var aboard: Int { buses.reduce(0) { $0 + $1.load } }
    var queue: Int { waiting.reduce(0, +) }
}

struct BusStop: Decodable, Identifiable {
    let id: UInt32
    let name: String
    let pos: CGPoint
}

enum BusSort: String, CaseIterable {
    case number = "Line", name = "Name", fleet = "Fleet", aboard = "On board", waiting = "Waiting"

    private func precedes(_ a: BusLine, _ b: BusLine) -> ComparisonResult {
        func compare(_ a: Int, _ b: Int) -> ComparisonResult {
            a == b ? .orderedSame : a < b ? .orderedAscending : .orderedDescending
        }
        return switch self {
        case .number: compare(Int(a.id), Int(b.id))
        case .name: a.name.localizedStandardCompare(b.name)
        case .fleet: compare(a.fleet, b.fleet)
        case .aboard: compare(a.aboard, b.aboard)
        case .waiting: compare(a.queue, b.queue)
        }
    }

    // Start with the busiest line, but with the first name.
    var descends: Bool { self != .number && self != .name }

    // Lines that are equal keep the order of their numbers.
    func order(_ lines: [BusLine], reversed: Bool) -> [BusLine] {
        let down = descends != reversed
        return lines.sorted {
            let result = precedes($0, $1)
            if result == .orderedSame { return $0.id < $1.id }
            return result == (down ? .orderedDescending : .orderedAscending)
        }
    }
}

struct BusBudget: Decodable {
    let cash, available, running: Int
    let free: Bool
}

// The internal 3D build also supplies the level at each sample. Stops
// are always on the ground, even when the bus travels over a bridge.
struct BusPoint: Decodable {
    let point: CGPoint
    let level: Double

    init(from decoder: Decoder) throws {
        var path = try decoder.unkeyedContainer()
        point = try CGPoint(x: path.decode(Double.self), y: path.decode(Double.self))
        level = path.isAtEnd ? 0 : try path.decode(Double.self)
    }
}

struct BusPlan: Decodable {
    let problem: String?
    let paths: [[BusPoint]]
    let seconds, reach: Double
    let legs, times: [Double]
}

func busCount(_ count: Int) -> String { "\(count) \(count == 1 ? "bus" : "buses")" }

func busDuration(_ seconds: Double) -> String {
    let minutes = Int((seconds * 6).rounded())
    if minutes < 60 { return "\(minutes) min" }
    return "\(minutes / 60) h" + (minutes % 60 == 0 ? "" : " \(minutes % 60) min")
}

struct BusDraft {
    static let nameLimit = 32
    let id: UInt32
    var name: String
    var colour: Int
    var stops: [CGPoint]
    var insertAt: Int?
    private var previous: [[CGPoint]] = []
    private var undone: [[CGPoint]] = []
    var fleet: Int
    var interval: UInt32
    var periods: [[Int]]

    init(_ line: BusLine) {
        self.init(id: line.id, name: line.name, colour: line.tint, from: line, fleet: line.buses.count)
    }

    // A new line, with the stops and the schedule of another one for a copy.
    init(_ label: NewBusLine, copying line: BusLine?, fleet: UInt32) {
        self.init(id: 0, name: label.name, colour: Int(label.colour), from: line, fleet: line?.buses.count ?? Int(fleet))
    }

    private init(id: UInt32, name: String, colour: Int, from line: BusLine?, fleet: Int) {
        self.id = id
        self.name = name
        self.colour = colour
        self.fleet = fleet
        stops = line?.stops ?? []
        interval = line?.interval ?? 10
        periods = line?.periods ?? []
    }

    var peak: Int { periods.map { $0[1] }.max() ?? fleet }

    // One period stands for the same service all day.
    var hours: [[Int]] { periods.isEmpty ? [[0, fleet]] : periods }

    mutating func setBuses(_ count: UInt32, in period: Int) {
        if periods.isEmpty { fleet = Int(count) } else { periods[period][1] = Int(count) }
    }

    var canUndo: Bool { !previous.isEmpty }
    var canRedo: Bool { !undone.isEmpty }
    mutating func add(_ point: CGPoint) {
        undone.removeAll()
        previous.append(stops)
        stops.insert(point, at: insertAt ?? stops.count)
        insertAt = nil
    }
    mutating func remove(_ index: Int) {
        undone.removeAll()
        previous.append(stops)
        stops.remove(at: index)
        insertAt = nil
    }
    mutating func undo() {
        guard let old = previous.popLast() else { return }
        undone.append(stops)
        stops = old
        insertAt = nil
    }
    mutating func redo() {
        guard let next = undone.popLast() else { return }
        previous.append(stops)
        stops = next
        insertAt = nil
    }

    private var coordinates: [Float] { stops.flatMap { [Float($0.x), Float($0.y)] } }
    var proposal: BusProposal {
        BusProposal(id: id, stops: coordinates, periods: Data(hours.joined().map { UInt8($0) }), interval: interval)
    }
    func plan(_ game: Game) throws -> BusPlan {
        guard let json = game.busPlan(stops: coordinates, id: id) else { throw TownError.damaged }
        return try decode(json)
    }
}

// What a line needs its route for: the way on the map and its words.
struct BusLineRoute {
    let id: UInt32
    let paths: [[BusPoint]]
    let notes: BusLineNotes?

    init(_ id: UInt32, _ game: Game) throws {
        self.id = id
        paths = try decode(game.busPaths(id: id))
        notes = game.busLineNotes(id: id)
    }
}

// A change that waits for a yes. It keeps the words and the change it was
// asked about, whatever the page shows by then.
struct BusQuestion {
    let words, confirm: String
    let edit: BusEdit
    var destructive = true

    // Pauses a line, or resumes one that has to buy buses.
    static func pause(_ line: BusLine, _ notes: BusLineNotes) -> BusQuestion {
        let edit = BusEdit.pause(id: line.id, paused: !line.paused)
        return line.paused ? BusQuestion(words: notes.resumeQuestion, confirm: "Confirm purchase", edit: edit, destructive: false)
            : BusQuestion(words: notes.pauseQuestion, confirm: "Confirm pause", edit: edit)
    }

    static func delete(_ line: BusLine, _ notes: BusLineNotes) -> BusQuestion {
        BusQuestion(words: notes.deleteQuestion, confirm: "Confirm deletion", edit: .removeLine(id: line.id))
    }

    static func remove(_ stop: BusStop) -> BusQuestion {
        BusQuestion(words: "Remove this stop?", confirm: "Remove stop", edit: .removeStop(id: stop.id))
    }
}

struct Transit {
    enum Page: Hashable { case manager, line(UInt32), report(UInt32), stop(UInt32), service, schedule }
    enum Request {
        case open, performance, inspect(Page), refresh(Page), tap(Stroke), preview, save, change(BusEdit)
        // A new line from a stop, a copy of a line or a change to it.
        case draft(line: UInt32?, copy: Bool, stop: UInt32?, page: Page?)
    }

    var lines: [BusLine] = []
    var stops: [BusStop] = []
    var paths: [UInt32: [[BusPoint]]] = [:]
    var budget: BusBudget?
    // The words for lines and stops, by their number.
    var notes: [UInt32: BusLineNotes] = [:]
    var stopNotes: [UInt32: BusStopNotes] = [:]
    // Lines to plan again. In a large town one takes milliseconds, so the
    // session plans them one at a time and the clock runs in between.
    var pending: [UInt32] = []
    var board: BusStopBoard?
    var report: BusReport?
    var move: BusMove?
    // The route of the draft.
    var plan: BusPlan?
    var draft: BusDraft?
    var quote: BusDraftNotes?
    var schedule: BusSchedule?
    // The player leaves a schedule with changes and has to decide.
    var leaving = false
    var question: BusQuestion?
    var placing = false
    var editing: Bool { placing || draft != nil }
    var page: Page?
    var focus: UInt32?
    // Hide the other lines while one is selected.
    var solo = false
    // One line alone has no switch for this, so it never hides anything.
    var alone: Bool { solo && focus != nil && draft == nil && lines.count > 1 }
    var problem: String?
    var busy = false
    private var turn = 0
    private var planned = ContinuousClock.now

    init() {}

    // Open the tool again. The line on its own and the routes in sight stay.
    init(reopening old: Transit) {
        solo = old.solo
        paths = old.paths
        notes = old.notes
    }

    // The schedule on screen is not the one the line has.
    var rescheduled: Bool {
        guard page == .schedule, let draft, let line = line(draft.id) else { return false }
        return draft.proposal != BusDraft(line).proposal
    }

    // What happens to the fleet on a save. The schedule has its own words.
    var fleetNote: String { (page == .schedule ? quote?.fleetInSchedule : quote?.fleet) ?? "" }

    func line(_ id: UInt32) -> BusLine? { lines.first { $0.id == id } }
    func stop(_ id: UInt32) -> BusStop? { stops.first { $0.id == id } }
    func stop(_ point: CGPoint) -> BusStop? { stops.first { $0.pos == point } }

    // Stops that no line uses stay in sight beside a line on its own.
    var visibleStops: [BusStop] {
        guard alone else { return stops }
        let hidden = lines.filter { $0.id != focus }.flatMap(\.stops)
        let kept = focus.flatMap { line($0)?.stops } ?? []
        return stops.filter { kept.contains($0.pos) || !hidden.contains($0.pos) }
    }

    // Every point of a route, to show all of it on the map.
    func frame(_ line: BusLine) -> CGRect {
        let points = line.stops + (paths[line.id] ?? []).joined().map(\.point)
        return points.reduce(CGRect.null) { $0.union(CGRect(origin: $1, size: .zero)) }
    }

    mutating func refreshService(_ game: Game) throws {
        lines = try decode(game.busLines())
        budget = try decode(game.busFinances()) as BusBudget
        if lines.count < 2 { solo = false }
    }

    private mutating func describeStops(_ game: Game) {
        stopNotes = Dictionary(uniqueKeysWithValues: game.busStopNotes().map { ($0.id, $0) })
    }

    mutating func refresh(_ game: Game) throws {
        try refreshService(game)
        stops = try decode(game.busStops())
        pending = lines.map(\.id)
        notes = notes.filter { line($0.key) != nil }
        paths = paths.filter { line($0.key) != nil }
    }

    mutating func receive(_ route: BusLineRoute) {
        pending.removeAll { $0 == route.id }
        paths[route.id] = route.paths
        notes[route.id] = route.notes
    }

    // Describing a line plans its route. While the clock runs, this happens
    // once a second at most, and the list renews one line each time.
    mutating func details(_ next: Page, _ game: Game, live: Bool = false, at now: ContinuousClock.Instant = .now) throws {
        page = next
        let due = !live || planned.duration(to: now) >= .seconds(1)
        if due { planned = now }
        switch next {
        case .line(let id):
            focus = id
            guard due else { break }
            let page = game.busLinePage(id: id)
            lines = try decode(page.lines)
            notes[id] = page.notes
            move = page.step
            if !live { describeStops(game) }
        case .report(let id):
            focus = id
            report = game.busReport(id: id)
        case .stop(let id):
            board = game.busStopBoard(id: id)
        case .manager:
            focus = nil
            describeStops(game)
            if !live {
                pending = lines.map(\.id)
            } else if due, !lines.isEmpty {
                turn += 1
                let id = lines[turn % lines.count].id
                notes[id] = game.busLineNotes(id: id)
            }
        case .service, .schedule: break
        }
    }

    private mutating func visit(_ next: Page, _ game: Game, live: Bool = false) throws {
        switch next {
        // A line brings the readings of all lines with it.
        case .line: break
        // These pages only name the lines, and the clock changes no name.
        case .report, .stop: if !live { try refreshService(game) }
        default: try refreshService(game)
        }
        try details(next, game, live: live)
    }

    // Take new readings only. The player may have opened something meanwhile.
    mutating func receive(_ live: Transit) {
        lines = live.lines
        budget = live.budget
        notes = live.notes
        stopNotes = live.stopNotes
        board = live.board
        report = live.report
        move = live.move
        turn = live.turn
        planned = live.planned
    }

    // Price the draft and plan its route again after every change to it.
    mutating func review(_ game: Game) throws {
        guard let draft else { return }
        let proposal = draft.proposal
        plan = try draft.plan(game)
        quote = game.busDraftNotes(draft: proposal)
        schedule = game.busSchedule(draft: proposal)
    }

    mutating func discard() {
        draft = nil
        plan = nil
        quote = nil
        schedule = nil
        leaving = false
    }

    private mutating func saved(_ result: BusResult, _ game: Game) throws -> Bool {
        guard result.problem.isEmpty else { problem = result.problem; return false }
        discard()
        placing = false
        try refresh(game)
        return true
    }

    // Only the session worker touches the game. Map movement never requests a route survey.
    mutating func apply(_ request: Request, game: Game) throws -> Bool {
        problem = nil
        switch request {
        case .open:
            try refresh(game)
            try details(.manager, game)
        // The days of the first line. Without a line the list says what to do.
        case .performance:
            try refresh(game)
            try details(lines.first.map { .report($0.id) } ?? .manager, game)
        case .inspect(let next): try visit(next, game)
        case .refresh(let current): try visit(current, game, live: true)
        case .draft(let id, let copy, let from, let next):
            let old = id.flatMap(line)
            if let old, !copy {
                draft = BusDraft(old)
            } else {
                draft = BusDraft(game.newBusLine(copy: id ?? 0), copying: old, fleet: game.defaultBusFleet())
            }
            if let start = from.flatMap(stop) { draft?.add(start.pos) }
            placing = false
            page = next
            try review(game)
        case .tap(let stroke):
            let p = stroke.point
            func distance(_ stop: BusStop) -> CGFloat { stroke.screenDistance(to: stop.pos) }
            let nearby = stops.min { distance($0) < distance($1) }.flatMap { distance($0) <= 18 ? $0 : nil }
            if draft == nil, let nearby {
                placing = false
                try refreshService(game)
                try details(.stop(nearby.id), game)
                return false
            }
            guard editing else {
                // A line under the finger opens. One more tap gives the next
                // line there. A line on its own hides the others from taps.
                let line = alone ? nil : game.busLineAt(x: Float(p.x), y: Float(p.y), reach: stroke.reach, selected: focus ?? 0)
                guard let line else { focus = nil; return false }
                try visit(.line(line), game)
                return false
            }
            let point: CGPoint
            if let nearby {
                point = nearby.pos
            } else {
                let target = game.busTarget(x: Float(p.x), y: Float(p.y), reach: stroke.reach)
                guard target.count == 2 else {
                    problem = "Choose a street at ground level."
                    return false
                }
                point = CGPoint(x: CGFloat(target[0]), y: CGFloat(target[1]))
            }
            if placing { return try apply(.change(.place(x: Float(point.x), y: Float(point.y))), game: game) }
            guard var next = draft, next.stops.count < 16 else { problem = "A line can have up to 16 stops."; return false }
            guard !next.stops.contains(where: { hypot($0.x - point.x, $0.y - point.y) < 24 }) else {
                problem = "Place stops at least 24 m apart."
                return false
            }
            next.add(point)
            draft = next
            try review(game)
        case .preview: try review(game)
        case .save:
            guard let draft else { return false }
            let result = game.saveBusLine(draft: draft.proposal, name: draft.name, colour: UInt8(draft.colour))
            guard try saved(result, game) else { return false }
            // The new route shows at once.
            receive(try BusLineRoute(result.id, game))
            if page == .schedule {
                try details(.line(result.id), game)
            } else {
                focus = result.id
                page = nil
            }
            return true
        case .change(let edit):
            let result = game.changeBus(edit: edit)
            guard try saved(result, game) else { return false }
            switch edit {
            case .place, .renameStop: try details(.stop(result.id), game)
            case .removeStop, .removeLine: try details(.manager, game)
            default: try details(.line(result.id), game)
            }
            return true
        }
        return false
    }
}

extension Session {
    func startLine(from stop: BusStop? = nil) {
        buses(.draft(line: nil, copy: false, stop: stop?.id, page: nil))
    }

    func editLine(_ line: BusLine, copy: Bool = false, page: Transit.Page? = nil) {
        buses(.draft(line: line.id, copy: copy, stop: nil, page: page))
    }

    // Back on a page of the sheet.
    func leaveBusPage() {
        switch transit.page {
        case .service: transit.page = nil
        case .schedule: if transit.rescheduled { transit.leaving = true } else { leaveSchedule() }
        case .report(let id): buses(.inspect(.line(id)))
        default: buses(.inspect(.manager))
        }
    }

    // A swipe took the sheet away. A schedule has nothing on the map to go on
    // with, so the sheet returns to the line, or the map asks first.
    func closeBusSheet() {
        if transit.page == .schedule { leaveBusPage() }
        transit.page = nil
    }

    func keepSchedule() {
        transit.leaving = false
        transit.page = .schedule
    }

    // A line that buys nothing resumes at once.
    func pauseLine(_ line: BusLine, _ notes: BusLineNotes) {
        if line.paused && notes.resumeQuestion.isEmpty {
            buses(.change(.pause(id: line.id, paused: false)))
        } else {
            transit.question = .pause(line, notes)
        }
    }

    func answerBusQuestion() {
        guard let question = transit.question else { return }
        transit.question = nil
        buses(.change(question.edit))
    }

    func leaveSchedule() {
        guard let id = transit.draft?.id else { return }
        transit.discard()
        buses(.inspect(.line(id)))
    }

    // The hour on the town clock.
    var hour: Int { Int(status?.clock.suffix(5).prefix(2) ?? "") ?? 12 }

    func showRoute(_ line: BusLine) {
        frame(transit.frame(line))
        transit.page = nil
    }

    func showOnMap(_ point: CGPoint, zoom: CGFloat = 1.5) {
        stopFollowing()
        focusInspection(point, zoom: zoom)
        transit.page = nil
    }
}
