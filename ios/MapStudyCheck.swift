import CoreGraphics
import Foundation

// The layers, the marks and the readings of the map, without a screen.
extension Check {
    static func checkMapHold() {
        let start = CGPoint(x: 100, y: 200)
        var hold = MapHold()
        // A finger that rolls a little still rests. One that pans does not,
        // also when it comes back.
        hold.down(start, fingers: 1)
        precondition(hold.point == start && !hold.shown)
        precondition(hold.rests(at: CGPoint(x: 104, y: 203)))
        hold.show()
        precondition(hold.shown)
        precondition(!hold.rests(at: CGPoint(x: 107, y: 200)) && !hold.shown && hold.point == nil)
        precondition(!hold.rests(at: start))
        hold.show()
        precondition(!hold.shown, "A pan can not bring up a reading")
        // The map moved on by itself and took the reading away. The lift is
        // still no tap.
        hold.down(start, fingers: 1)
        hold.show()
        hold.lose()
        precondition(hold.point == nil && hold.shown)
        hold.end()
        precondition(!hold.shown)
        // The second finger of a pinch ends it.
        hold.down(start, fingers: 2)
        precondition(hold.point == nil && !hold.rests(at: start))
    }

    static func checkStudyPlaces() {
        let room = CGRect(x: 8, y: 60, width: 374, height: 700)
        let size = CGSize(width: 200, height: 80)
        // Above the finger, and towards the middle of the screen.
        for x in stride(from: CGFloat(0), through: 390, by: 13) {
            for y in stride(from: CGFloat(60), through: 760, by: 14) {
                let finger = CGPoint(x: x, y: y)
                let card = ReadingPlace.frame(size, finger: finger, target: nil, in: room)
                precondition(room.contains(card) && !card.insetBy(dx: -8, dy: -8).contains(finger))
                if y > 200 { precondition(card.maxY <= y - 44) }
            }
        }
        // Clear of the building it is about, but by the finger on a long road.
        let plot = CGRect(x: 80, y: 300, width: 60, height: 120)
        precondition(ReadingPlace.frame(size, finger: CGPoint(x: 100, y: 400), target: plot, in: room).maxY == 290)
        let road = CGRect(x: 190, y: -400, width: 20, height: 1800)
        precondition(ReadingPlace.frame(size, finger: CGPoint(x: 200, y: 400), target: road, in: room).maxY == 356)
        // Under the key of a layer. The bars and the key lie over the card, so
        // it never goes under one, also with large text on a phone on its side.
        let upright = CGRect(x: 0, y: 59, width: 390, height: 751), side = CGRect(x: 0, y: 0, width: 750, height: 372)
        for (safe, onItsSide, key) in [(upright, false, CGFloat(180)), (upright, false, 320), (side, true, 139), (side, true, 0)] {
            let clear = ReadingPlace.room(in: safe, bar: 54, key: key, onItsSide: onItsSide)
            let free = ReadingPlace.room(in: safe, bar: 54, key: 0, onItsSide: onItsSide)
            precondition(clear.minY == safe.minY + 62 + key && clear.maxY == safe.maxY - (onItsSide ? 68 : 116))
            for size in [CGSize(width: 200, height: 78), CGSize(width: 240, height: 120), CGSize(width: 292, height: 130)] {
                for x in stride(from: CGFloat(4), to: safe.maxX, by: 26) {
                    for y in stride(from: clear.minY, to: clear.maxY, by: 9) {
                        let finger = CGPoint(x: x, y: y)
                        let (card, overKey) = ReadingPlace.frame(size, finger: finger, target: nil, in: safe, bar: 54, key: key,
                                                                 onItsSide: onItsSide)
                        precondition((overKey ? free : clear).contains(card) && !card.contains(finger), "\(size) \(finger) \(card)")
                        precondition(!overKey || key > 0)
                    }
                }
            }
        }
        // The usual card leaves the key alone.
        precondition(!ReadingPlace.frame(size, finger: CGPoint(x: 160, y: 460), target: nil, in: upright, bar: 54, key: 180,
                                         onItsSide: false).overKey)
        precondition(!ReadingPlace.frame(CGSize(width: 200, height: 78), finger: CGPoint(x: 400, y: 290), target: nil, in: side,
                                         bar: 54, key: 139, onItsSide: true).overKey)

        // The newest label comes first, and one that covers a plot goes.
        let box = NotePlaces.box(at: CGPoint(x: 100, y: 200), size: CGSize(width: 80, height: 20))
        precondition(box == CGRect(x: 60, y: 171, width: 80, height: 20))
        let boxes = [box, box.offsetBy(dx: 30, dy: 5), box.offsetBy(dx: 0, dy: 200), box.offsetBy(dx: -80, dy: 300)]
        func shown(most: Int? = nil, taken: [CGRect] = [], plot: CGRect = .null) -> [Bool] {
            NotePlaces.shown(boxes, room: room, taken: taken, most: most) { $0.intersects(plot) }
        }
        precondition(shown() == [false, true, true, true])
        precondition(shown(plot: CGRect(x: 150, y: 180, width: 10, height: 10)) == [true, false, true, true])
        precondition(shown(taken: [boxes[2]]) == [false, true, false, true])
        // Far out only two, and none across the edge.
        precondition(shown(most: 1) == [false, false, true, false])
        precondition(shown(most: 0) == [false, false, false, false])

        // Names of links along a row of shops move apart. The last finds no room.
        let row = (0..<6).map { CGPoint(x: 100 + 20 * CGFloat($0), y: 300) as CGPoint? }
        precondition(LinkNames.places(row).map { $0?.y } == [300, 281, 338, 262, 357, nil])
        precondition(LinkNames.places([nil, row[0]]) == [nil, row[0]])
        precondition(LinkNames.spoken(["Food in · late", "", "Steel out · just now", "Food in · late"])
            == ["Food in · late, 2 links", "Steel out · just now"])
    }

    // In the largest town: seven kinds of links, the links of one building, the
    // field over the ground, the rings, and a finger that rests.
    @MainActor
    static func checkMapStudy(store: TownStore) async throws {
        let file = try Data(contentsOf: URL(fileURLWithPath: "app/src/towns/playtests/level-100.json"))
        let town = try store.add(file)
        _ = town.game.advance(steps: 600)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let study = session.mapStudy, map = session.map!
        let view = CGRect(x: map.lots[0].bounds.midX - 200, y: map.lots[0].bounds.midY - 400, width: 400, height: 800)
        func look(until done: () -> Bool) async throws {
            for _ in 0..<200 where !done() {
                study.look(session, view: view)
                try await Task.sleep(for: .milliseconds(20))
            }
            precondition(done())
        }
        try await look { study.hasField }
        precondition(study.rings.count <= 3 && study.rings.map(\.rank) == Array([1, 2, 3].prefix(study.rings.count)))
        precondition(study.field == nil)

        // Freight.
        session.showLayer(.logistics)
        await session.waitForInput()
        var freight = session.overlay!
        precondition(freight.layer.scale.bands.map(\.label) == freight.freight!.states.map(\.name))
        precondition(freight.layer.scale.bands.map(\.rgb) == freight.freight!.states.map { Int($0.colour) })
        precondition(freight.counts == freight.freight!.states.map { Int($0.count) })
        precondition(!freight.freight!.focused && freight.counts.reduce(0, +) == freight.groups.count)
        let trader = map.lots.first { lot in
            _ = town.game.inspect(request: .building(x: lot.plot.x, y: lot.plot.y))
            return town.game.freightLinks().links.contains { !$0.caption.isEmpty }
        }!.plot
        session.inspect(.building(x: trader.x, y: trader.y))
        await session.waitForInput()
        freight = session.overlay!
        precondition(freight.freight!.focused && freight.freight!.links.count <= 24, "The card picks the links at once")
        session.filterLayer(freight.groups[0])
        await session.waitForInput()
        session.findNext(in: CGSize(width: 350, height: 600))
        await session.waitForInput()
        precondition(session.overlay!.selected.map { session.overlay!.groups[$0] } == freight.groups[0])
        // The mark is about one building. Its neighbour with as many links has none.
        var seen: [[UInt32]: Plot] = [:]
        var twins: (Plot, Plot)?
        for lot in map.lots where twins == nil {
            _ = town.game.inspect(request: .building(x: lot.plot.x, y: lot.plot.y))
            let found = town.game.freightLinks()
            guard found.focused, let state = found.links.first?.state else { continue }
            let key = [UInt32(found.links.count), state]
            if let twin = seen[key] { twins = (twin, lot.plot) } else { seen[key] = lot.plot }
        }
        session.inspect(.building(x: twins!.0.x, y: twins!.0.y))
        await session.waitForInput()
        session.filterLayer(session.overlay!.groups[0])
        session.findNext(in: CGSize(width: 350, height: 600))
        await session.waitForInput()
        let marked = session.overlay!.selected!, links = session.overlay!.freight!.links.count
        // A pause reads the layer again.
        session.playing = true
        session.playing = false
        await session.waitForInput()
        precondition(session.overlay!.selected == marked, "It stays while the same building is picked")
        session.inspect(.building(x: twins!.1.x, y: twins!.1.y))
        await session.waitForInput()
        precondition(session.overlay!.freight!.links.count == links && session.overlay!.selected == nil)
        session.dismissInspection()
        await session.waitForInput()
        precondition(session.overlay!.freight!.focused == false)

        // Noise. One group alone shows its plots, and the field goes.
        session.showLayer(.noise)
        await session.waitForInput()
        try await look { study.field != nil }
        precondition(study.field!.mode == .noise && study.hint.hasPrefix("Purple") && session.overlay!.hasField)
        precondition(fieldCovers(ground: study.field!.ground, left: Float(view.minX), top: Float(view.minY),
                                 right: Float(view.maxX), bottom: Float(view.maxY)))
        session.filterLayer(1)
        await session.waitForInput()
        try await look { study.field == nil }
        session.showLayer(.air)
        await session.waitForInput()
        try await look { study.field?.mode == .air }
        precondition(study.hint.hasPrefix("Amber"))
        session.showLayer(nil)
        await session.waitForInput()
        try await look { study.field == nil }

        // A finger that rests on a building reads it. The card stays as it was.
        let home = map.lots[0].plot, finger = CGPoint(x: 50, y: 60)
        let place = CGPoint(x: CGFloat(home.x), y: CGFloat(home.y))
        func hold() async throws -> Duration {
            let start = ContinuousClock.now
            study.press(finger, fingers: 1, in: session) { (place, 1.6) }
            while study.reading == nil, .now - start < .seconds(30) { try await Task.sleep(for: .milliseconds(5)) }
            return .now - start
        }
        let took = try await hold()
        precondition(took >= MapHold.delay, "Too early")
        precondition(study.reading?.kind == .building && session.inspector.request == nil)
        precondition(study.release() && study.reading == nil)
        // The map moves on under the finger. The lift opens no other card.
        _ = try await hold()
        study.lose()
        precondition(study.reading == nil && study.release() && !study.release())
        // A finger is wider than a pointer, so beside a road it still reads it.
        let road = map.roads.max { $0.bounds.width + $0.bounds.height < $1.bounds.width + $1.bounds.height }!
        var line: [CGPoint] = []
        road.path.applyWithBlock { line.append($0.pointee.points[0]) }
        let a = line[line.count / 2 - 1], b = line[line.count / 2], length = hypot(b.x - a.x, b.y - a.y)
        let beside = CGPoint(x: (a.x + b.x) / 2 - (b.y - a.y) / length * 10, y: (a.y + b.y) / 2 + (b.x - a.x) / length * 10)
        precondition(MapStudy.read(town.game, at: beside, zoom: 1.2, layer: .none)?.kind == .road)
        // A tap, a pan and a pinch get none.
        study.press(finger, fingers: 1, in: session) { (place, 1.6) }
        precondition(!study.release())
        study.press(finger, fingers: 1, in: session) { (place, 1.6) }
        study.drag(to: CGPoint(x: 80, y: 60))
        try await Task.sleep(for: MapHold.delay * 2)
        await session.waitForInput()
        precondition(study.reading == nil && !study.release(), "A pan")
        study.press(finger, fingers: 2, in: session) { (place, 1.6) }
        try await Task.sleep(for: MapHold.delay * 2)
        await session.waitForInput()
        precondition(study.reading == nil && !study.release(), "A pinch")
    }
}
