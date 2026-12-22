import Foundation

extension Check {
    @MainActor
    static func checkTowns(root: URL, input: Data, output: String) async throws {
        precondition(StartMap(seedText: " 0 ") == .seed(0))
        precondition(StartMap(seedText: "4294967295") == .seed(.max))
        for bad in ["", "-1", "+1", "3.14", "1a", "4294967296"] {
            precondition(StartMap(seedText: bad) == nil)
        }

        try await checkSavedTowns(root: root.appendingPathComponent("Rows"), input: input)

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

private final class DrawCount: @unchecked Sendable {
    var value = 0
}

private func checkSavedTowns(root: URL, input: Data) async throws {
    precondition(savedTownSummary(people: 312, bytes: 48 * 1024 - 5) == "312 people · 48 KB")
    precondition(savedTownSummary(people: 1, bytes: 1) == "1 person · 1 KB")
    precondition(savedTownSummary(people: 0, bytes: 1_300_000) == "0 people · 1.2 MB")
    precondition(savedTownSummary(people: nil, bytes: 2048) == "Unreadable save · 2 KB")
    let picture = SavedPicture(file: UUID(), modified: 12, people: 3)
    precondition(SavedPicture(name: picture.name) == picture && SavedPicture(name: "notes.txt") == nil)

    let store = TownStore(directory: root.appendingPathComponent("Towns"))
    let folder = root.appendingPathComponent("Pictures")
    let count = DrawCount()
    let towns = SavedTowns(store: store, folder: folder) { map in
        count.value += 1
        return Data("\(map.roads.count) roads".utf8)
    }
    func names() -> [String] { (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [] }
    let town = try store.add(input)
    var slot = try store.slots()[0]
    let people = town.game.advance(steps: 0).people
    let bytes = try Data(contentsOf: store.file(slot)).count
    let first = await towns.read(slot)!
    precondition(first.summary == savedTownSummary(people: Int(people), bytes: bytes) && first.picture != nil)
    // The picture is made once for each version of the file.
    let again = await towns.read(slot)!
    precondition(count.value == 1 && again.summary == first.summary && again.picture == first.picture)
    try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSince1970: 9)], ofItemAtPath: store.file(slot).path)
    _ = await towns.read(slot)
    precondition(count.value == 2 && names().count == 1)
    // The old picture stays when a new one cannot be written.
    let old = names()
    try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSince1970: 10)], ofItemAtPath: store.file(slot).path)
    try FileManager.default.setAttributes([.posixPermissions: 0o555], ofItemAtPath: folder.path)
    let unwritten = await towns.read(slot)!
    precondition(unwritten.picture != nil && names() == old)
    try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: folder.path)
    _ = await towns.read(slot)
    precondition(names().count == 1 && names() != old)
    // Nothing new goes into the save or beside it, so nothing new is uploaded.
    let kept = try FileManager.default.contentsOfDirectory(atPath: store.directory.path)
    let size = try Data(contentsOf: store.file(slot)).count
    precondition(kept.count == 2 && size == bytes)

    try Data("{".utf8).write(to: store.file(slot))
    let damaged = await towns.read(slot)!
    precondition(damaged.summary == "Unreadable save · 1 KB" && damaged.picture == nil && names().isEmpty)
    try input.write(to: store.file(slot))
    _ = await towns.read(slot)
    precondition(names().count == 1)
    await towns.clean([slot])
    precondition(names().count == 1)
    await towns.clean([])
    precondition(names().isEmpty)
    slot.revision = UUID()
    let missing = await towns.read(slot)
    precondition(missing == nil)
}
