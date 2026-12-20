// The iOS hop of the round trip between the three games. It imports each
// town file into a fresh TownStore, as the Import button does, writes a
// summary of what the app reads from it, plays some ticks, saves, and
// writes the slot's file, which is what Export shares.
// scripts/interop.sh compiles it with the app's own town code.
//
//   interop <ticks> <input folder> <output folder>
//
// It takes every town file in the input folder and leaves the summaries
// that an earlier hop wrote there.
import Foundation

let arguments = CommandLine.arguments
guard arguments.count == 4, let ticks = Int(arguments[1]) else {
    fatalError("Usage: interop <ticks> <input folder> <output folder>")
}
let input = URL(fileURLWithPath: arguments[2])
let output = URL(fileURLWithPath: arguments[3])
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
let towns = try FileManager.default.contentsOfDirectory(atPath: input.path)
    .filter { $0.hasSuffix(".json") && !$0.hasSuffix(".summary.json") }
    .map { String($0.dropLast(5)) }
    .sorted()
guard !towns.isEmpty else { fatalError("No towns in \(input.path)") }

// The same fields as summary() in scripts/interop.mjs.
struct Goal: Encodable {
    let unplaced: UInt32
    let completed: UInt32
    let total: UInt32
    let tally: String?
}

struct Summary: Encodable {
    let name: String?
    let map: String
    let level: UInt32
    let budget: Int32
    let clock: String
    let people: UInt32
    let roads: Int
    let buildings: Int
    let tokens: Int
    let lines: Int
    let stops: Int
    let goal: Goal?

    init(_ town: Town) throws {
        let status = town.game.advance(steps: 0)
        let map = town.game.map()
        let mission = town.game.progression().mission
        func count(_ json: String) throws -> Int {
            try (JSONSerialization.jsonObject(with: Data(json.utf8)) as? [Any]).map(\.count) ?? -1
        }
        name = town.name
        self.map = town.mapTitle
        level = status.level
        budget = status.budget
        clock = status.clock
        people = status.people
        roads = map.oneWay.count
        buildings = map.buildings.count / 6
        tokens = Int(map.tiles[5])
        lines = try count(town.game.busLines())
        stops = try count(town.game.busStops())
        goal = mission.map { Goal(unplaced: $0.unplaced, completed: $0.completed, total: $0.total, tally: $0.challenge?.tally) }
    }

    // Keep the nulls: the web summary has them too.
    func encode(to encoder: Encoder) throws {
        var keys = encoder.container(keyedBy: CodingKeys.self)
        try keys.encode(name, forKey: .name)
        try keys.encode(map, forKey: .map)
        try keys.encode(level, forKey: .level)
        try keys.encode(budget, forKey: .budget)
        try keys.encode(clock, forKey: .clock)
        try keys.encode(people, forKey: .people)
        try keys.encode(roads, forKey: .roads)
        try keys.encode(buildings, forKey: .buildings)
        try keys.encode(tokens, forKey: .tokens)
        try keys.encode(lines, forKey: .lines)
        try keys.encode(stops, forKey: .stops)
        try keys.encode(goal, forKey: .goal)
    }

    enum CodingKeys: String, CodingKey {
        case name, map, level, budget, clock, people, roads, buildings, tokens, lines, stops, goal
    }
}

extension Goal {
    func encode(to encoder: Encoder) throws {
        var keys = encoder.container(keyedBy: CodingKeys.self)
        try keys.encode(unplaced, forKey: .unplaced)
        try keys.encode(completed, forKey: .completed)
        try keys.encode(total, forKey: .total)
        try keys.encode(tally, forKey: .tally)
    }

    enum CodingKeys: String, CodingKey {
        case unplaced, completed, total, tally
    }
}

for name in towns {
    let store = TownStore(
        directory: FileManager.default.temporaryDirectory
            .appendingPathComponent("roadwright-interop-\(UUID().uuidString)"))
    defer { try? FileManager.default.removeItem(at: store.directory) }
    let town = try store.add(Data(contentsOf: input.appendingPathComponent(name + ".json")))
    try JSONEncoder().encode(Summary(town)).write(to: output.appendingPathComponent(name + ".summary.json"))
    var left = ticks
    while left > 0 {
        let steps = min(left, Int(UInt16.max))
        _ = town.game.advance(steps: UInt16(steps))
        left -= steps
    }
    try store.save(town)
    try store.raw(town.id).write(to: output.appendingPathComponent(name + ".json"))
}
