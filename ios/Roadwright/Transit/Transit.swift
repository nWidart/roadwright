import Foundation

private func decode<T: Decodable>(_ text: String) throws -> T {
    try JSONDecoder().decode(T.self, from: Data(text.utf8))
}

struct BusLine: Decodable, Identifiable {
    struct Vehicle: Decodable {
        let load, next: Int
        let pos: CGPoint
    }
    let id: UInt32
    let name: String
    let colour: Int?
    let paused, broken, unfunded: Bool
    let stops: [CGPoint]
    let buses: [Vehicle]
    let waiting: [Int]
    let seats, scheduled: Int
    let periods: [[Int]]
    let interval: UInt32

    var status: String {
        if broken { return "Route broken" }
        if paused { return "Paused" }
        if unfunded { return "Out of funds" }
        return scheduled == 0 ? "Off duty" : "\(scheduled) in service"
    }
}

struct BusStop: Decodable, Identifiable {
    let id: UInt32
    let name: String
    let pos: CGPoint
    let transfers: Int
}

struct BusArrival: Decodable {
    let line: UInt32
    let bus: Int
    let towards: String
    let seconds: Double
    let here, starts: Bool
    var estimate: String {
        if here { return "Here" }
        if seconds < 1 / 6 { return starts ? "Now" : "Due" }
        return "≈ " + busDuration(seconds)
    }
    let queue: [Destination]

    struct Destination: Decodable {
        let name: String
        let count: Int
        init(from decoder: Decoder) throws {
            var pair = try decoder.unkeyedContainer()
            name = try pair.decode(String.self)
            count = try pair.decode(Int.self)
        }
    }
}

struct BusDay: Decodable {
    let day, boarded, completed, connections, missed, full, departures: Int
    let partial, partialFinances: Bool
    let left, missedConnections: Int
    let avgWait: Double?
    let costs, fares, funding, cars: Int?
    let hourly: [[Int]]
}

struct BusBudget: Decodable {
    let cash, price, daily, owned, available, running: Int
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
    let demand, connections, gained, lost: Int
    let seconds, reach: Double
    let legs, times: [Double]
    let shifts: [Int]
}

func busDuration(_ seconds: Double) -> String {
    let minutes = Int((seconds * 6).rounded())
    if minutes < 60 { return "\(minutes) min" }
    return "\(minutes / 60) h" + (minutes % 60 == 0 ? "" : " \(minutes % 60) min")
}

struct BusDraft {
    let id: UInt32
    var stops: [CGPoint]
    var insertAt: Int?
    private var previous: [[CGPoint]] = []
    private var undone: [[CGPoint]] = []
    var fleet: Int
    var interval: UInt32
    var periods: [[Int]]

    init(_ line: BusLine? = nil) {
        id = line?.id ?? 0
        stops = line?.stops ?? []
        fleet = line?.buses.count ?? 1
        interval = line?.interval ?? 10
        periods = line?.periods ?? []
    }

    func purchase(_ budget: BusBudget, replacing line: BusLine?) -> Int {
        guard !budget.free, line?.paused != true else { return 0 }
        return max(0, peak - (line?.buses.count ?? 0) - budget.available) * budget.price
    }

    var peak: Int { periods.map { $0[1] }.max() ?? fleet }

    func daily(_ cost: Int) -> Double {
        guard let first = periods.first else { return Double(fleet * cost) }
        let ends = periods.dropFirst().map { $0[0] } + [first[0] + 24]
        let hours = zip(periods, ends).reduce(0) { $0 + ($1.1 - $1.0[0]) * $1.0[1] }
        return Double(hours * cost) / 24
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
    var service: BusEdit {
        let hours = periods.isEmpty ? [[0, fleet]] : periods
        return .service(id: id, stops: coordinates, periods: Data(hours.joined().map { UInt8($0) }), interval: interval)
    }
    func plan(_ game: Game) throws -> BusPlan {
        guard let json = game.busPlan(stops: coordinates, id: id) else { throw TownError.damaged }
        return try decode(json)
    }
}

struct Transit {
    enum Page: Hashable { case manager, line(UInt32), stop(UInt32), service }
    enum Request {
        case open, inspect(Page), tap(Stroke), preview, change(BusEdit)
    }

    var lines: [BusLine] = []
    var stops: [BusStop] = []
    var paths: [UInt32: [[BusPoint]]] = [:]
    var budget: BusBudget?
    var arrivals: [BusArrival] = []
    var history: [BusDay] = []
    var draft: BusDraft?
    var plan: BusPlan?
    var placing = false
    var editing: Bool { placing || draft != nil }
    var page: Page?
    var focus: UInt32?
    var problem: String?
    var busy = false

    func line(_ id: UInt32) -> BusLine? { lines.first { $0.id == id } }
    func stop(_ point: CGPoint) -> BusStop? { stops.first { $0.pos == point } }

    mutating func refreshService(_ game: Game) throws {
        lines = try decode(game.busLines())
        budget = try decode(game.busFinances()) as BusBudget
    }

    mutating func refresh(_ game: Game) throws {
        try refreshService(game)
        stops = try decode(game.busStops())
        paths.removeAll()
        for line in lines { paths[line.id] = try decode(game.busPaths(id: line.id)) as [[BusPoint]] }
    }

    mutating func details(_ next: Page, _ game: Game) throws {
        page = next
        switch next {
        case .line(let id):
            focus = id
            history = try decode(game.busHistory(id: id))
        case .stop(let id):
            arrivals = try decode(game.busArrivals(id: id))
        case .manager: focus = nil
        case .service: break
        }
    }

    // Only the session worker touches the game. Map movement never requests a route survey.
    mutating func apply(_ request: Request, game: Game) throws -> Bool {
        problem = nil
        switch request {
        case .open:
            try refresh(game)
            page = .manager
        case .inspect(let next):
            try refreshService(game)
            try details(next, game)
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
            guard editing else { focus = nil; return false }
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
            plan = try next.plan(game)
            draft = next
        case .preview:
            if let draft, draft.id == 0 { budget = try decode(game.busFinances()) as BusBudget }
            plan = try draft?.plan(game)
        case .change(let edit):
            let result = game.changeBus(edit: edit)
            guard result.problem.isEmpty else { problem = result.problem; return false }
            draft = nil
            plan = nil
            placing = false
            try refresh(game)
            switch edit {
            case .place, .renameStop: try details(.stop(result.id), game)
            case .removeStop, .removeLine: try details(.manager, game)
            case .service: focus = result.id; page = nil
            default: try details(.line(result.id), game)
            }
            return true
        }
        return false
    }
}

extension Session {
    func startLine(_ line: BusLine? = nil, from stop: BusStop? = nil) {
        transit.page = nil
        transit.placing = false
        transit.plan = nil
        transit.draft = BusDraft(line)
        if let stop { transit.draft?.add(stop.pos) }
        buses(.preview)
    }
}
