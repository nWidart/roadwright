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
        let bridged = decks.contains { !$0.cover.indices(in: box).isEmpty }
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
        // What a deck above may have to hide.
        var places = levels[0].map(place)
        if let scene, !scene.closedPlots.isEmpty { places += close(scene.closedPlots, view) }
        let painter = FlatPainter(ctx, zoom: zoom, scale: zoom, art: art)
        for deck in decks where bridged {
            // From farther away a shadow is no wider than a few pixels.
            if zoom >= FlatLife.shownFrom { painter.shade(by: deck, on: places) }
            painter.wipe(deck, on: places)
            draw(levels[deck.level])
            places += levels[deck.level].map(place)
        }
        if bridged && !alone { ctx.endTransparencyLayer() }
        if let scene, let life { people(scene, life, in: view) }
    }

    // The place of a vehicle, whichever way it stands.
    private func place(_ car: Car) -> FlatScene.Box {
        let model = art.vehicles[min(car.kind, art.vehicles.count - 1)]
        let half = hypot(model.length, model.width) / 2 * (zoom < art.detailFrom ? VehiclePose.growth(zoom: zoom) : 1)
        let middle = CGPoint(x: car.point.x - cos(car.heading) * model.length / 2,
                             y: car.point.y - sin(car.heading) * model.length / 2)
        return FlatScene.box(CGRect(x: middle.x - half, y: middle.y - half, width: 2 * half, height: 2 * half))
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
    private func close(_ plots: [Plot], _ view: CGRect) -> [FlatScene.Box] {
        ctx.setFillColor(FlatArt.colour(art.colours.CLOSED, alpha: 0.7))
        return plots.compactMap { plot in
            let at = CGPoint(x: CGFloat(plot.x), y: CGFloat(plot.y))
            guard view.insetBy(dx: -80, dy: -80).contains(at) else { return nil }
            ctx.saveGState()
            ctx.translateBy(x: at.x, y: at.y)
            ctx.rotate(by: CGFloat(plot.facing) - .pi / 2)
            ctx.fill(CGRect(x: -CGFloat(plot.width) / 2, y: -CGFloat(plot.depth) / 2,
                            width: CGFloat(plot.width), height: CGFloat(plot.depth)))
            ctx.restoreGState()
            let half = hypot(CGFloat(plot.width), CGFloat(plot.depth)) / 2
            return FlatScene.box(CGRect(origin: at, size: .zero).insetBy(dx: -half, dy: -half))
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
    // The longest that a vehicle takes to turn in, in seconds.
    private static let turning = 5.0

    // Knows who stands in which bay.
    private let parking = Parking()
    private var standing: [FlatTraffic.Car] = []
    // Until then one of them still turns in.
    private var busy = -Double.infinity
    // How many wait, by the id of the stop: its place in a look changes with
    // the stops of the town.
    private var queues: [UInt32: Int] = [:]
    // What this was made from.
    private var look: (life: StreetLife, scene: FlatScene)?

    // False if everyone is where they were. `edits` is the state of the town
    // that the look saw. The stops and lots of another state are not those of
    // the scene, so such a look is no use.
    @discardableResult
    mutating func update(_ life: StreetLife, scene: FlatScene, edits: UInt32) -> Bool {
        guard edits == scene.edits else { return false }
        if let look, look.scene === scene, look.life.parked == life.parked, look.life.arrivals == life.arrivals,
           look.life.queues == life.queues { return false }
        // A home that grows by itself brings a lot, and is no edit.
        if look?.scene !== scene { parking.setLots(lots: scene.parking) }
        look = (life, scene)
        queues = [:]
        for stop in scene.shelters where life.queues.indices.contains(Int(stop.index)) {
            queues[stop.id] = Int(life.queues[Int(stop.index)])
        }
        standing = vehicles(life, at: .infinity)
        busy = stride(from: 6, to: life.arrivals.count, by: 7).map { Double(life.arrivals[$0]) + Self.turning }.max() ?? -.infinity
        return true
    }

    func waiting(at stop: BusShelter) -> Int { queues[stop.id] ?? 0 }

    // The time in the town of what is drawn, between the last two ticks.
    static func now(_ status: Status, blend: CGFloat) -> Double {
        (Double(status.tick) + Double(blend) - 1) / 10
    }

    func cars(at now: Double, in view: CGRect) -> [FlatTraffic.Car] {
        let cars = look.map { now < busy ? vehicles($0.life, at: now) : standing } ?? []
        return cars.filter { view.contains($0.point) }
    }

    private func vehicles(_ life: StreetLife, at now: Double) -> [FlatTraffic.Car] {
        var life = life
        life.time = Float(now)
        let rows = parking.vehicles(life: life)
        return stride(from: 0, to: rows.motion.count, by: VehiclePose.stride).map { i in
            FlatTraffic.Car(point: rows.motion.point(i), heading: CGFloat(rows.motion[i + 2]),
                            kind: Int(rows.positions[i + 4]), paint: Int(rows.positions[i + 3]))
        }
    }
}
