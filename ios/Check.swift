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
        let preview = town.game.previewStreet(startX: 130, startY: 400, x: 370, y: 400, reach: 12)!
        precondition(preview.allowed && town.game.buildStreet(id: preview.id))
        try store.save(town)
        // Both ways of placing a street must produce the web editor's result.
        for aim in [true, false] {
            let session = Session(store: TownStore(directory: root.appendingPathComponent(aim ? "Aim" : "Draw")))
            session.load(.file(URL(fileURLWithPath: CommandLine.arguments[1])))
            await session.waitForInput()
            precondition(session.status?.budget == 3000)
            session.street(aim: aim)
            if aim {
                session.camera = Camera(x: 137, y: 400, zoom: 1.05)
                await session.waitForInput()
                precondition(session.target?.x == 130)
                session.startStreet()
                session.camera = Camera(x: 370, y: 400, zoom: 1.05)
            } else {
                session.point(point, reach: 12)
                session.point(CGPoint(x: 370, y: 400), reach: 12)
            }
            await session.waitForInput()
            precondition(session.preview?.cost == 240)
            session.build()
            await session.waitForInput()
            precondition(session.status?.budget == 2760 && session.saved)
            session.export(session.slots[0].id)
            await session.waitForInput()
            let exported = try Town(id: UUID(), data: session.document!.data)
            precondition(exported.game.save() == town.game.save())
            precondition(session.bar == .play && session.canUndo)
            session.toggleMenu()
            precondition(session.bar == .menu && session.canUndo)
            if aim {
                session.toggleMenu()
                session.street(aim: false)
                session.point(point, reach: 12)
                session.point(CGPoint(x: 370, y: 460), reach: 12)
                await session.waitForInput()
                precondition(session.preview != nil && session.canUndo)
            }
            session.undo()
            await session.waitForInput()
            precondition(session.bar == (aim ? .street : .menu))
            precondition(session.start == nil && session.preview == nil)
            precondition(session.status?.budget == 3000 && !session.canUndo)
            session.street(aim: false)
            session.point(point, reach: 12)
            session.point(CGPoint(x: 370, y: 400), reach: 12)
            session.back()
            await session.waitForInput()
            precondition(session.preview == nil && session.start == nil && session.drawing)
            session.back()
            precondition(!session.drawing)
        }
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
