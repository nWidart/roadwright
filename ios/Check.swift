import Foundation

@main
struct Check {
    @MainActor
    static func main() async throws {
        let input = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = TownStore(directory: root)
        let town = try store.add(input)
        let drawing = MapPaths(town.game.map())
        precondition(drawing.roads.count == 2)
        precondition(drawing.terrain.first?.kind == 3 && drawing.terrain.last?.kind == 2)
        let camera = town.camera!
        let middle = CGPoint(x: 201, y: 437)
        let touch = CGPoint(x: 75, y: 437)
        let point = camera.world(touch, center: middle)
        precondition(point == CGPoint(x: 130, y: 400))
        let zoomed = camera.zoomed(by: 2, at: touch, center: middle)
        precondition(zoomed.world(touch, center: middle) == point)
        // The map extends under the camera cutout and the toolbar. The loupe must not.
        let portrait = CGRect(x: 0, y: 59, width: 430, height: 728)
        let landscape = CGRect(x: 59, y: 0, width: 814, height: 290)
        let compact = CGRect(x: 0, y: 0, width: 568, height: 206)
        for area in [portrait, landscape, compact] {
            for x in stride(from: area.minX - 60, through: area.maxX + 60, by: 4) {
                for y in stride(from: area.minY - 40, through: area.maxY + 100, by: 4) {
                    let finger = CGPoint(x: x, y: y)
                    let lens = Magnifier(finger: finger, bounds: area)
                    precondition((120...168).contains(lens.frame.width) && lens.frame.width == lens.frame.height)
                    precondition(area.insetBy(dx: 8, dy: 8).contains(lens.frame))
                    precondition(!lens.frame.insetBy(dx: -36, dy: -36).contains(finger))
                }
            }
        }
        // The lens should clear the road even when both ends are outside it.
        let tip = CGPoint(x: 215, y: 430)
        let large = Magnifier(finger: tip, bounds: portrait)
        precondition(large.frame.width == 168 && large.center.y < tip.y)
        let vertical = [CGPoint(x: 215, y: 80), tip]
        let clear = Magnifier(finger: tip, bounds: portrait, avoiding: [vertical])
        precondition(!clear.frame.contains(large.center))
        let nearTop = CGPoint(x: 215, y: 245)
        let small = Magnifier(finger: nearTop, bounds: portrait, previous: large.side)
        precondition(small.center.y < nearTop.y && small.frame.width == 136)
        let blocked = Magnifier(finger: tip, bounds: portrait, avoiding: [
            [CGPoint(x: 215, y: 80), CGPoint(x: 215, y: 770)],
            [CGPoint(x: 0, y: 430), CGPoint(x: 430, y: 430)],
        ])
        precondition(blocked.frame.width == 120)
        // A little thumb motion still counts as a tap. A bowed stroke
        // from the pin works even when no street leads into it yet.
        for zoom in [0.5, 2.0] {
            var trace = Stroke(.zero, zoom: zoom)
            trace.move(CGPoint(x: 4 / zoom, y: 1 / zoom))
            precondition(trace.shape(from: .zero) == .straight)
            trace.move(CGPoint(x: 50 / zoom, y: 20 / zoom))
            trace.move(CGPoint(x: 100 / zoom, y: 0))
            precondition(trace.shape(from: .zero) == .bend(x: Float(50 / zoom), y: Float(40 / zoom)))
        }
        let preview = town.game.previewStreet(
            startX: 130, startY: 400, x: 370, y: 400, reach: 12, shape: .straight)!
        precondition(preview.allowed && town.game.buildStreet(id: preview.id))
        try store.save(town)
        let session = Session(store: TownStore(directory: root.appendingPathComponent("Build")))
        session.load(.file(URL(fileURLWithPath: CommandLine.arguments[1])))
        await session.waitForInput()
        session.street()
        let left = CGPoint(x: 137, y: 400)
        let right = CGPoint(x: 370, y: 400)
        func tap(_ p: CGPoint) { session.touch(Stroke(p, zoom: 1.05), ended: true) }
        tap(CGPoint(x: 250, y: 400))
        await session.waitForInput()
        precondition(session.start == nil && session.status?.budget == 3000)
        // Release both taps before the first snap has come back from Rust.
        tap(left)
        tap(right)
        await session.waitForInput()
        precondition(session.status?.budget == 2760 && session.saved)
        precondition(session.start == right && session.drawing && session.canUndo)
        session.export(session.slots[0].id)
        await session.waitForInput()
        let exported = try Town(id: UUID(), data: session.document!.data)
        precondition(exported.game.save() == town.game.save())
        session.stopDrawing()
        session.junctions()
        tap(CGPoint(x: 250, y: 400))
        await session.waitForInput()
        precondition(session.junction.panel == nil && session.notice != nil)
        tap(left)
        await session.waitForInput()
        let panel = session.junction.panel!
        precondition(panel.approaches.count == 3 && panel.lanes.count == 6)
        precondition(panel.entries.map(\.id) == panel.approaches.map(\.id))
        precondition(panel.approaches.contains { $0.direction == "East" && $0.sign == 1 })
        let arm = panel.approaches.first { $0.direction == "North" }!
        session.changeJunction(.sign(road: arm.road, kind: 2))
        await session.waitForInput()
        precondition(session.saved && session.junction.panel!.approaches.contains { $0.sign == 2 })
        session.changeJunction(.lights(on: true))
        await session.waitForInput()
        precondition(session.junction.panel!.lit && !session.status!.lamps.isEmpty)
        // The kind comes before x and y. Lamps sit on the approach at the crossing.
        let lamps = session.status!.lamps
        let lamp = JunctionControl(lamps, at: 0)
        precondition(hypot(lamp.point.x - point.x, lamp.point.y - point.y) < 20)
        session.export(session.slots[0].id)
        await session.waitForInput()
        let lit = try Town(id: UUID(), data: session.document!.data)
        precondition(lit.game.junction(node: panel.node)!.lit)
        session.undo()
        await session.waitForInput()
        precondition(session.junction.panel?.lit == false && session.status!.lamps.isEmpty)
        session.redo()
        await session.waitForInput()
        precondition(session.junction.panel?.lit == true && !session.status!.lamps.isEmpty)
        session.undo()
        await session.waitForInput()
        session.undo()
        await session.waitForInput()
        precondition(session.junction.panel?.lanes == panel.lanes)
        session.undo()
        await session.waitForInput()
        precondition(session.junction.panel == nil && !session.canUndo)
        session.street()
        tap(left)
        tap(right)
        await session.waitForInput()
        tap(right)
        await session.waitForInput()
        precondition(session.start == nil && session.drawing && session.canUndo)
        session.stopDrawing()
        session.toggleMenu()
        session.undo()
        await session.waitForInput()
        precondition(session.bar == .menu && session.status?.budget == 3000)
        session.street()
        tap(left)
        await session.waitForInput()
        precondition(session.start == point)
        var bend = Stroke(CGPoint(x: 250, y: 325), zoom: 1.05)
        bend.move(right)
        session.touch(bend, ended: false)
        await session.waitForInput()
        let curve = session.preview!
        precondition(curve.allowed && curve.cost > 240 && session.status?.budget == 3000)
        session.cancelTouch()
        await session.waitForInput()
        precondition(session.preview == nil && session.start == point && !session.canUndo)
        // A burst of motion should only publish the latest preview. A
        // release must still use the final touch, even before a redraw.
        var updates = 0
        let observation = session.objectWillChange.sink { updates += 1 }
        for x in 200...300 {
            var motion = bend
            motion.move(CGPoint(x: x, y: 380))
            session.touch(motion, ended: false)
        }
        await session.waitForInput()
        observation.cancel()
        precondition(updates <= 2 && session.preview?.line.last == 380)
        session.touch(Stroke(left, zoom: 1), ended: false)
        session.touch(bend, ended: true)
        await session.waitForInput()
        precondition(session.preview == nil && session.corner == nil)
        precondition(session.status?.budget == 3000 - curve.cost && session.start == right)
        session.undo()
        await session.waitForInput()
        precondition(session.start == point && session.status?.budget == 3000 && session.drawing)
        tap(CGPoint(x: 75, y: 305))
        await session.waitForInput()
        precondition(session.start == point && session.status?.budget == 3000 && !session.canUndo)
        session.clearStart()
        tap(CGPoint(x: 36, y: 100))
        tap(CGPoint(x: 140, y: 100))
        tap(CGPoint(x: 140, y: 200))
        await session.waitForInput()
        precondition(session.start == CGPoint(x: 130, y: 200) && session.canUndo)
        session.undo()
        await session.waitForInput()
        precondition(session.start == CGPoint(x: 130, y: 100) && session.canUndo)
        var follow = Stroke(session.start!, zoom: 1)
        follow.move(CGPoint(x: 195, y: 160))
        session.touch(follow, ended: false)
        await session.waitForInput()
        precondition(session.preview?.allowed == true && session.preview!.line.count > 6)
        session.stopDrawing()
        await session.waitForInput()
        precondition(!session.drawing && session.start == nil && session.preview == nil)
        // River crossing starts with no cards. An unlimited copy leaves
        // the original slot, deck, camera and roads alone.
        let original = session.slots[0].id
        let originalRoads = session.map!.snapshot.roads
        precondition(session.choices.allSatisfy { $0.remaining == 0 })
        let deck = session.choices
        precondition(deck.allSatisfy { !$0.available })
        precondition(deck[0].shortName == "Small home" && deck[0].summary == "3 residents")
        precondition(deck[3].shortName == "Small shop" && deck[3].summary.contains("shoppers"))
        precondition(deck[9].summary.contains("only") && deck[9].summary.contains("workers"))
        precondition(deck[15].summary.contains("Iron ore → Steel"))
        var card = deck[0]
        card.remaining = 1
        precondition(card.available)
        session.load(.unlimited)
        await session.waitForInput()
        precondition(session.slots.count == 2 && session.slots[0].id != original)
        precondition(session.choices.count == 16 && session.choices.allSatisfy { $0.remaining == nil })
        precondition(session.choices.allSatisfy { $0.available })
        precondition(Set(session.choices.map(\.kind)) == [0, 1, 2, 3])
        precondition(session.map!.snapshot.roads == originalRoads)
        let count = session.map!.snapshot.buildings.count
        let home = CGPoint(x: 150, y: 405)
        let destination = CGPoint(x: 150, y: 470)
        precondition(session.buildingTool == .place(0))
        session.touch(Stroke(home, zoom: 1), ended: false)
        await session.waitForInput()
        precondition(session.site?.allowed == true && session.map!.snapshot.buildings.count == count)
        session.cancelTouch()
        tap(home)
        tap(home)
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count + 6 && session.notice != nil)
        session.buildings(.move)
        tap(home)
        tap(destination)
        await session.waitForInput()
        precondition(session.selection == nil && session.saved)
        session.export(session.slots[0].id)
        await session.waitForInput()
        let movedFile = URL(fileURLWithPath: CommandLine.arguments[2] + ".buildings.json")
        try session.document!.data.write(to: movedFile)
        session.buildings(.remove)
        tap(destination)
        await session.waitForInput()
        precondition(session.selection?.plot.y == 470 && session.map!.snapshot.buildings.count == count + 6)
        session.clearStart()
        session.removeSelected()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count + 6)
        tap(destination)
        await session.waitForInput()
        session.removeSelected()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count + 6)
        session.redo()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.buildings.count == count + 6)
        // Interleave roads and buildings. The first Undo restores the
        // road pin. The next one must not leave a pin on a removed plot.
        session.street()
        tap(CGPoint(x: 130, y: 100))
        tap(CGPoint(x: 140, y: 200))
        await session.waitForInput()
        precondition(session.map!.snapshot.roads != originalRoads)
        session.undo()
        await session.waitForInput()
        precondition(session.start == CGPoint(x: 130, y: 100))
        session.undo()
        await session.waitForInput()
        precondition(session.start == nil && session.map!.snapshot.buildings.count == count + 6)
        session.load(.slot(original))
        await session.waitForInput()
        precondition(session.choices.allSatisfy { $0.remaining == 0 })
        precondition(session.map!.snapshot.buildings.count == count)
        let roads = Session.roads
        precondition(roads.count == 12 && session.status?.level == 1)
        session.street(roads[1])
        precondition(!session.drawing)
        let oldBudget = session.status?.budget
        session.load(.allTools)
        await session.waitForInput()
        precondition(session.slots.first?.id != original && session.status?.level == 5)
        precondition(session.status?.budget == oldBudget)
        session.street(roads[0])
        tap(CGPoint(x: 130, y: 170))
        session.street(roads[1])
        tap(CGPoint(x: 130, y: 75))
        await session.waitForInput()
        precondition(session.map!.roads.contains { $0.width == CGFloat(roads[1].width) })
        session.undo()
        await session.waitForInput()
        precondition(session.start == CGPoint(x: 130, y: 170))
        session.street(roads[11], paired: true)
        await session.waitForInput()
        precondition(session.start == nil && session.paired)
        tap(CGPoint(x: 150, y: 680))
        tap(CGPoint(x: 350, y: 680))
        await session.waitForInput()
        precondition(session.canUndo && session.map!.directions.count == 2)
        session.street(roads[0])
        session.undo()
        await session.waitForInput()
        precondition(session.start == nil && session.map!.snapshot.roads == originalRoads)
        session.load(.slot(original))
        await session.waitForInput()
        precondition(session.road.index == 0 && !session.paired && session.status?.level == 1)
        precondition(session.map!.snapshot.roads == originalRoads)
        var broken = try JSONSerialization.jsonObject(with: input) as! [String: Any]
        for (key, value) in [
            ("people", -1 as Any), ("people", 99), ("map", -1), ("camera", [:]),
            ("name", String(repeating: "🚘", count: 25)), ("game", "AQID"), ("game", "/////w=="),
        ] {
            var bad = broken
            bad[key] = value
            let data = try JSONSerialization.data(withJSONObject: bad)
            precondition((try? store.add(data)) == nil)
        }
        let reopened = try TownStore(directory: root).resume()!
        precondition(reopened.game.save() == town.game.save())
        try reopened.export().write(to: URL(fileURLWithPath: CommandLine.arguments[2]))
        broken["camera"] = NSNull()
        broken["map"] = UInt32.max
        let other = try store.add(JSONSerialization.data(withJSONObject: broken))
        let file = try JSONSerialization.jsonObject(with: other.export()) as! [String: Any]
        precondition(file["camera"] is NSNull)
        precondition(other.id != town.id)
        let first = try store.open(town.id)
        precondition(first.game.save() == town.game.save())
        try await checkPlayback(store: store)
        try await checkRoadRemoval(store: TownStore(directory: root.appendingPathComponent("Remove")), input: input)
    }
}
