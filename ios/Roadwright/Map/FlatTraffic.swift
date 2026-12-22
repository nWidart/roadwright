import CoreGraphics
import Foundation

// The vehicles, parked cars and waiting people of the flat map. All of it is
// drawn on every frame, over the cached pictures of the ground.
struct FlatTraffic {
    let art: FlatArt
    let ctx: CGContext
    let zoom: CGFloat

    init(_ ctx: CGContext, zoom: CGFloat, art: FlatArt = .shared) {
        self.ctx = ctx
        self.zoom = zoom
        self.art = art
    }

    struct Car {
        let point: CGPoint
        let heading: CGFloat
        let kind, paint: Int
        var stopped = false
    }

    private static let brakeLight = CGColor(srgbRed: 1, green: 0.13, blue: 0.08, alpha: 1)

    // `alone` is true for a view that holds nothing but this. Where a road
    // passes over others, its place is wiped clean to show the deck below.
    func draw(_ status: Status, scene: FlatScene?, life: FlatLife?, blend: CGFloat, alone: Bool) {
        let clip = ctx.boundingBoxOfClipPath
        let view = clip.insetBy(dx: -12, dy: -12)
        ctx.saveGState()
        defer { ctx.restoreGState() }
        // A deck just out of view can still have its shadow in it.
        let box = FlatScene.box(clip.insetBy(dx: -8, dy: -8))
        let decks = scene?.decks ?? []
        let covers = decks.map { $0.cover.visible(box) }
        let bridged = covers.contains { !$0.isEmpty }
        if bridged && !alone { ctx.beginTransparencyLayer(auxiliaryInfo: nil) }

        var levels = Array(repeating: [Car](), count: 3)
        var raised: [Int: Int] = [:]
        if bridged {
            for i in stride(from: 0, to: status.raised.count - 2, by: 3) {
                let height = status.raised[i + 1] + Float(blend) * (status.raised[i + 2] - status.raised[i + 1])
                if height >= 0.02 { raised[Int(status.raised[i])] = min(2, max(1, Int(height.rounded()))) }
            }
        }
        let (positions, motion) = (status.positions, status.motion)
        for i in stride(from: 0, to: positions.count, by: VehiclePose.stride) {
            let pose = VehiclePose(positions: positions, motion: motion, at: i, blend: blend)
            guard view.contains(pose.point) else { continue }
            // Two poses in the same place, so the lights stay steady between
            // steps and on pause.
            let stopped = positions[i] == motion[i] && positions[i + 1] == motion[i + 1]
            levels[raised[i / VehiclePose.stride] ?? 0].append(Car(point: pose.point, heading: pose.heading,
                kind: Int(positions[i + 4]), paint: Int(positions[i + 3]), stopped: stopped))
        }
        if let life, zoom >= FlatLife.shownFrom { levels[0] += life.cars(at: FlatLife.now(status, blend: blend), in: view) }
        draw(levels[0])
        if let scene, !scene.closedPlots.isEmpty { close(scene.closedPlots, view) }
        let painter = FlatPainter(ctx, zoom: zoom, scale: zoom, art: art)
        for (deck, cover) in zip(decks, covers) where bridged {
            // From farther away a shadow is no wider than a few pixels.
            if zoom >= FlatLife.shownFrom { painter.shade(by: deck, on: levels[..<deck.level].joined().map(place)) }
            painter.wipe(cover)
            draw(levels[deck.level])
        }
        if bridged && !alone { ctx.endTransparencyLayer() }
        if let scene, let life { people(scene, life, in: view) }
    }

    // The place of a vehicle, whichever way it stands.
    private func place(_ car: Car) -> CGRect {
        let model = art.vehicles[min(car.kind, art.vehicles.count - 1)]
        let half = hypot(model.length, model.width) / 2
        let middle = CGPoint(x: car.point.x - cos(car.heading) * model.length / 2,
                             y: car.point.y - sin(car.heading) * model.length / 2)
        return CGRect(x: middle.x - half, y: middle.y - half, width: 2 * half, height: 2 * half)
    }

    func draw(_ cars: [Car]) {
        guard zoom >= art.detailFrom else { return boxes(cars) }
        for car in cars {
            let model = art.vehicles[min(car.kind, art.vehicles.count - 1)]
            ctx.saveGState()
            ctx.translateBy(x: car.point.x, y: car.point.y)
            ctx.rotate(by: car.heading)
            for coat in model.looks[car.paint % model.looks.count].coats {
                ctx.setFillColor(coat.fill ?? art.ink)
                ctx.addPath(coat.path)
                ctx.fillPath()
            }
            if zoom >= 3, car.stopped {
                ctx.setFillColor(Self.brakeLight)
                let side = model.width / 2
                ctx.fill(CGRect(x: -model.length - 0.1, y: -side + 0.15, width: 0.45, height: 0.5))
                ctx.fill(CGRect(x: -model.length - 0.1, y: side - 0.65, width: 0.45, height: 0.5))
            }
            ctx.restoreGState()
        }
    }

    // From far away a vehicle is a plain box. They grow round their middle, to
    // stay in sight over a town. Each is filled alone: one path with boxes all
    // over the screen takes many times as long.
    private func boxes(_ cars: [Car]) {
        let grow = VehiclePose.growth(zoom: zoom)
        var groups: [Int: [Car]] = [:]
        for car in cars {
            let kind = min(car.kind, art.vehicles.count - 1)
            groups[kind * 64 + car.paint % art.vehicles[kind].looks.count, default: []].append(car)
        }
        for (key, cars) in groups {
            let model = art.vehicles[key / 64]
            ctx.setFillColor(model.looks[key % 64].far)
            let long = model.length * grow, wide = model.width * grow
            let box = CGRect(x: -(model.length + long) / 2, y: -wide / 2, width: long, height: wide)
            for car in cars {
                let place = CGAffineTransform(translationX: car.point.x, y: car.point.y).rotated(by: car.heading)
                ctx.move(to: CGPoint(x: box.minX, y: box.minY).applying(place))
                ctx.addLine(to: CGPoint(x: box.maxX, y: box.minY).applying(place))
                ctx.addLine(to: CGPoint(x: box.maxX, y: box.maxY).applying(place))
                ctx.addLine(to: CGPoint(x: box.minX, y: box.maxY).applying(place))
                ctx.fillPath()
            }
        }
    }

    // Workplaces that closed are grey, with the cars on them.
    private func close(_ plots: [Plot], _ view: CGRect) {
        ctx.setFillColor(FlatArt.colour(art.colours.CLOSED, alpha: 0.7))
        for plot in plots where view.insetBy(dx: -80, dy: -80).contains(CGPoint(x: CGFloat(plot.x), y: CGFloat(plot.y))) {
            ctx.saveGState()
            ctx.translateBy(x: CGFloat(plot.x), y: CGFloat(plot.y))
            ctx.rotate(by: CGFloat(plot.facing) - .pi / 2)
            ctx.fill(CGRect(x: -CGFloat(plot.width) / 2, y: -CGFloat(plot.depth) / 2,
                            width: CGFloat(plot.width), height: CGFloat(plot.depth)))
            ctx.restoreGState()
        }
    }

    private func people(_ scene: FlatScene, _ life: FlatLife, in view: CGRect) {
        let painter = FlatPainter(ctx, zoom: zoom, scale: zoom, art: art)
        for stop in scene.shelters {
            let waiting = life.waiting(at: stop)
            guard waiting > 0, view.contains(CGPoint(x: CGFloat(stop.kerbX), y: CGFloat(stop.kerbY))),
                  let place = painter.shelterPlace(FlatScene.place(stop)) else { continue }
            for person in art.shelter.people.prefix(waiting) { painter.paint(person, at: place) }
        }
    }
}

// Who is parked and who waits in the visible part of the map, from the last
// look. Everyone keeps their space while others come and go.
struct FlatLife {
    // Smaller than this, a parked car is a speck.
    static let shownFrom: CGFloat = 0.65

    private struct Arrival {
        let car: FlatTraffic.Car
        let start: Double
    }

    private struct Lot {
        var bays: [CGPoint] = []
        var heading: CGFloat = 0
        var loading: CGPoint?
        var loadingHeading: CGFloat = 0
        var slots: [Int?] = []
        var entering: [Int: Arrival] = [:]
        var delivery: Arrival?
    }

    private var lots: [UInt32: Lot] = [:]
    // How many wait, by the id of the stop: its place in a look changes with
    // the stops of the town.
    private var queues: [UInt32: Int] = [:]
    // What this was made from.
    private var look: (life: StreetLife, edits: UInt32)?

    // The same rules as Parking.update and pullIn in app/src/map/parking.ts.
    // False if everyone is where they were. `edits` is the state of the town
    // that the look saw. The stops and lots of another state are not those of
    // the scene, so such a look is no use.
    @discardableResult
    mutating func update(_ life: StreetLife, scene: FlatScene, edits: UInt32) -> Bool {
        guard edits == scene.edits else { return false }
        if let look, look.edits == edits, look.life.parked == life.parked, look.life.arrivals == life.arrivals,
           look.life.queues == life.queues { return false }
        look = (life, edits)
        queues = [:]
        for stop in scene.shelters where life.queues.indices.contains(Int(stop.index)) {
            queues[stop.id] = Int(life.queues[Int(stop.index)])
        }
        var people: [UInt32: Set<Int>] = [:]
        life.parked.eachPair { people[UInt32($0), default: []].insert(Int($1)) }
        var next: [UInt32: Lot] = [:]
        func lot(_ id: UInt32) -> Lot? {
            if let lot = next[id] { return lot }
            guard let site = scene.parking[id] else { return nil }
            var lot = Lot()
            lot.bays = site.look.bays.map { $0.applying(site.place) }
            lot.heading = site.look.heading + site.facing
            lot.loading = site.look.loading?.applying(site.place)
            lot.loadingHeading = site.look.loadingHeading + site.facing
            lot.slots = lots[id]?.slots ?? []
            if lot.slots.count != lot.bays.count { lot.slots = Array(repeating: nil, count: lot.bays.count) }
            return lot
        }
        for i in stride(from: 0, to: life.arrivals.count - 6, by: 7) {
            let row = life.arrivals[i..<(i + 7)].map { $0 }
            guard var place = lot(UInt32(row[0])) else { continue }
            let arrival = Arrival(car: FlatTraffic.Car(point: row.point(3), heading: CGFloat(row[5]),
                kind: Int(row[2]), paint: Int(row[1])), start: Double(row[6]))
            if arrival.car.kind > 0 { place.delivery = arrival } else { place.entering[arrival.car.paint] = arrival }
            next[UInt32(row[0])] = place
        }
        for (id, waiting) in people {
            guard var place = lot(id) else { continue }
            var waiting = waiting
            for i in place.slots.indices {
                if let person = place.slots[i], waiting.remove(person) == nil { place.slots[i] = nil }
            }
            // A full lot shows some of them. Give one who drives in a space.
            for person in waiting.sorted() {
                let free = place.slots.firstIndex { $0 == nil }
                    ?? (place.entering[person] == nil ? nil : place.slots.firstIndex { place.entering[$0!] == nil })
                if let free { place.slots[free] = person }
            }
            next[id] = place
        }
        // A lot that nobody uses any more keeps no one.
        for (id, place) in next where people[id] == nil { next[id]!.slots = place.slots.map { _ in nil } }
        lots = next
        return true
    }

    func waiting(at stop: BusShelter) -> Int { queues[stop.id] ?? 0 }

    // The time in the town of what is drawn, between the last two ticks.
    static func now(_ status: Status, blend: CGFloat) -> Double {
        (Double(status.tick) + Double(blend) - 1) / 10
    }

    func cars(at now: Double, in view: CGRect) -> [FlatTraffic.Car] {
        var cars: [FlatTraffic.Car] = []
        for lot in lots.values {
            guard let first = lot.bays.first, view.insetBy(dx: -80, dy: -80).contains(first) else { continue }
            for (bay, person) in zip(lot.bays, lot.slots) {
                if let person { cars.append(Self.pullIn(person, bay, lot.heading, now, lot.entering[person])) }
            }
            if let truck = lot.delivery, let bay = lot.loading {
                cars.append(Self.pullIn(truck.car.paint, bay, lot.loadingHeading, now, truck))
            }
        }
        return cars.filter { view.contains($0.point) }
    }

    // A place on the road is the front bumper. Turn the whole vehicle round
    // its middle, ending nose first against the wheel stop.
    private static func pullIn(_ paint: Int, _ bay: CGPoint, _ heading: CGFloat, _ now: Double, _ from: Arrival?) -> FlatTraffic.Car {
        let kind = from?.car.kind ?? 0
        let half = [2.25, 3.25, 5.25][min(kind, 2)]
        var (x, y, heading) = (bay.x, bay.y, heading)
        if let from, now < from.start + 5 {
            let dx = cos(from.car.heading), dy = sin(from.car.heading)
            let sx = from.car.point.x - half * dx, sy = from.car.point.y - half * dy
            let distance = hypot(x - sx, y - sy)
            let t = min(1, max(0, now - from.start) / min(5, 1 + distance / 5))
            let u = 1 - t, reach = distance * 0.4
            func axis(_ a: Double, _ b: Double, _ d: Double, _ end: Double) -> (Double, Double) {
                let c = a + reach * d, e = b - reach * end
                return (u * u * u * a + 3 * u * u * t * c + 3 * u * t * t * e + t * t * t * b,
                        u * u * (c - a) + 2 * u * t * (e - c) + t * t * (b - e))
            }
            let (px, vx) = axis(sx, x, dx, cos(heading))
            let (py, vy) = axis(sy, y, dy, sin(heading))
            (x, y, heading) = (px, py, atan2(vy, vx))
        }
        return FlatTraffic.Car(point: CGPoint(x: x + half * cos(heading), y: y + half * sin(heading)),
                               heading: heading, kind: kind, paint: paint)
    }
}

private extension Array where Element == Float {
    func eachPair(_ visit: (Float, Float) -> Void) {
        for i in stride(from: 0, to: count - 1, by: 2) { visit(self[i], self[i + 1]) }
    }
}
