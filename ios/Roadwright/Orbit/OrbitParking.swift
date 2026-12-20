import Foundation

// Occupancy comes from the same frame as the moving vehicles. Keep each
// person in the same space while others leave, even when a lot is full.
struct OrbitParking {
    struct Bay {
        let center, heading: SIMD2<Float>

        func car(_ id: UInt32) -> OrbitVehicle {
            let model = OrbitVehicle.models[0]
            let nose = center + heading * (model.length / 2)
            return OrbitVehicle(pose: SIMD4(nose.x, nose.y, 0, 0),
                                heading: heading, kind: 0,
                                tint: model.paint[Int(id) % model.paint.count])
        }
    }

    private let bays: [UInt32: [Bay]]
    private var slots = [UInt32: [UInt32?]]()
    private var lastTick: UInt64?
    private(set) var cars = [OrbitVehicle]()

    init(bays: [UInt32: [Bay]]) {
        self.bays = bays
    }

    mutating func update(_ people: [UInt32], tick: UInt64) {
        guard lastTick != tick else { return }
        lastTick = tick
        var waiting = [UInt32: Set<UInt32>]()
        for i in stride(from: 0, to: people.count, by: 2) {
            waiting[people[i], default: []].insert(people[i + 1])
        }
        cars.removeAll(keepingCapacity: true)
        for (plot, spaces) in bays {
            guard var occupants = waiting[plot] else {
                slots[plot] = nil
                continue
            }
            var row = slots[plot] ?? Array(repeating: nil, count: spaces.count)
            for i in row.indices {
                if let id = row[i], occupants.remove(id) == nil { row[i] = nil }
            }
            var arrivals = occupants.sorted().makeIterator()
            for i in row.indices {
                if row[i] == nil { row[i] = arrivals.next() }
                if let id = row[i] { cars.append(spaces[i].car(id)) }
            }
            slots[plot] = row
        }
    }
}
