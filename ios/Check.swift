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
        let portrait = CGRect(x: 0, y: 0, width: 390, height: 844)
        let landscape = CGRect(x: 0, y: 0, width: 844, height: 390)
        for screen in [portrait, landscape] {
            for finger in [CGPoint(x: 12, y: 140), CGPoint(x: screen.maxX - 10, y: 330)] {
                let lens = Magnifier(finger: finger, bounds: screen)
                precondition(screen.contains(lens.frame) && !lens.frame.contains(finger))
            }
        }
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
        session.touch(bend, ended: true)
        await session.waitForInput()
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
    }
}
