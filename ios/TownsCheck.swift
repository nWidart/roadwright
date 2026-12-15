import Foundation

extension Check {
    @MainActor
    static func checkTowns(root: URL, input: Data, output: String) async throws {
        precondition(StartMap(seedText: " 0 ") == .seed(0))
        precondition(StartMap(seedText: "4294967295") == .seed(.max))
        for bad in ["", "-1", "+1", "3.14", "1a", "4294967296"] {
            precondition(StartMap(seedText: bad) == nil)
        }

        // A pre-library index has no map details. Its files must survive new games.
        let store = TownStore(directory: root)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let old = UUID()
        let index = root.appendingPathComponent("towns.json")
        let path = root.appendingPathComponent(old.uuidString + ".json")
        try input.write(to: path)
        try Data(#"[{"id":"\#(old)","title":"Old town","created":100}]"#.utf8).write(to: index)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        precondition(session.slots.first?.title == "Old town" && session.map != nil)
        let starts: [StartMap] = [
            .seed(0), .seed(.max), .classic(.hamlet), .classic(.river), .classic(.freight), .classic(.peak),
        ]
        for (i, start) in starts.enumerated() {
            session.load(.new(start, name: "  École \(i)  "))
            await session.waitForInput()
            precondition(session.error == nil && session.slots.count == i + 2)
            let slot = session.slots[0]
            precondition(slot.title == "École \(i)" && slot.mapTitle == start.title)
            precondition(session.camera == nil && !session.canUndo && session.saved)
            let resumed = try store.resume()!
            precondition(resumed.id == slot.id && resumed.name == slot.title)
            session.export(slot.id)
            await session.waitForInput()
            try session.document!.data.write(to: URL(fileURLWithPath: output + ".\(i).json"))
        }
        let previous = session.slots[0]
        session.load(.new(.classic(.peak), name: "   "))
        await session.waitForInput()
        precondition(session.slots[0].title == "Morning peak")
        session.load(.new(.classic(.peak), name: ""))
        await session.waitForInput()
        precondition(session.slots[0].title == "Morning peak 2")
        precondition(Set(session.slots.map(\.id)).count == starts.count + 3)
        precondition((try? store.raw(old)) == input)
        session.load(.slot(previous.id))
        await session.waitForInput()
        precondition(session.slots.first?.id == previous.id)
        let ids = session.slots.map(\.id)
        let before = try store.resume()!.game.save()
        session.rename("  West / End  ")
        await session.waitForInput()
        let renamed = try store.resume()!
        precondition(renamed.name == "West / End" && renamed.game.save() == before)
        precondition(session.slots.map(\.id) == ids && session.slots.first?.filename == "West _ End")
        precondition(session.slots.first?.created == previous.created)
        session.export(previous.id)
        await session.waitForInput()
        let exported = try Town(id: UUID(), data: session.document!.data)
        precondition(exported.name == renamed.name && exported.game.save() == before)
        session.load(.new(.classic(.hamlet), name: String(repeating: "🚘", count: 25)))
        await session.waitForInput()
        precondition(session.error != nil && session.slots.map(\.id) == ids)
        session.error = nil
        let damaged = Data("damaged".utf8)
        try damaged.write(to: path)
        session.load(.file(path))
        await session.waitForInput()
        precondition(session.error != nil && session.slots.map(\.id) == ids)
        session.error = nil
        session.load(.slot(old))
        await session.waitForInput()
        precondition(session.error != nil && session.slots.map(\.id) == ids)
        precondition((try? store.resume()?.id) == previous.id)
        session.export(old)
        await session.waitForInput()
        precondition(session.document?.data == damaged)
        // Even when launch fails, export must return the original file.
        try input.write(to: path)
        _ = try store.open(old)
        try damaged.write(to: path)
        let recovery = Session(store: store)
        recovery.load(.resume)
        await recovery.waitForInput()
        precondition(recovery.map == nil && recovery.slots.first?.id == old)
        recovery.export(old)
        await recovery.waitForInput()
        precondition(recovery.document?.data == damaged)
        recovery.load(.new(.seed(42), name: ""))
        await recovery.waitForInput()
        precondition(recovery.slots[0].title == "Map 42" && recovery.map != nil)
        precondition((try? store.raw(old)) == damaged)

        let transfer = root.appendingPathComponent("West End.json")
        try exported.export().write(to: transfer)
        let prior = recovery.slots.map(\.id)
        recovery.load(.file(transfer))
        await recovery.waitForInput()
        let imported = try store.resume()!
        precondition(imported.id != previous.id && imported.name == "West / End")
        precondition(imported.game.save() == before && recovery.slots[0].mapTitle == "Morning peak")
        precondition(recovery.slots.dropFirst().map(\.id) == prior)
    }
}
