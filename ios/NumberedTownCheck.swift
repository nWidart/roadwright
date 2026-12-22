import Foundation

// The towns that ios/roundtrip.mjs made on a numbered map.
struct NumberedTowns: Decodable {
    let first, midnight, second, shift, queue: String

    init(input: String) throws {
        let data = try Data(contentsOf: URL(fileURLWithPath: input + ".goals"))
        self = try JSONDecoder().decode(Self.self, from: data)
    }
}

extension Check {
    // A save does not hold the rules of a numbered map. Take every way into a
    // town and see which rules it plays by.
    @MainActor
    static func checkNumberedTowns(root: URL, input: String, output: String) async throws {
        let towns = try NumberedTowns(input: input)
        let store = TownStore(directory: root)
        let server = CloudServer()
        let cloud = CloudSaves(api: Supabase { try await server.respond($0) },
            credentials: LoginStore(read: { nil }, write: { _ in }))
        let session = Session(store: store, cloud: cloud)
        func settle() async {
            await session.waitForInput()
            await cloud.waitForSync()
            await session.waitForInput()
            precondition(session.error == nil)
        }
        // Only a numbered map has a guide on its goal card.
        func numbered() async -> Bool {
            let town = await session.townProgress()!
            precondition(town.card == nil || (town.objective == nil) == (town.card?.guide.isEmpty == false))
            return town.card?.guide.isEmpty == false
        }
        func enter(_ source: Source) async -> Bool {
            session.load(source)
            await settle()
            return await numbered()
        }
        cloud.signIn(session) { _ in "example" }
        await settle()

        let fresh = await enter(.new(.seed(3_733_755_443), name: "New"))
        precondition(fresh)
        let id = session.slots[0].id
        // The save drops the rules, so look at the town before anything saves it.
        let made = try Town(start: .seed(3_733_755_443), name: "Made", sandbox: false)
        precondition(made.game.generatedPlay())
        // This shows that a new town starts as the web's numbered map does. It
        // does not show that the app makes a map up again when its land is
        // poor, as the web does: no number is known for which that happens,
        // so both ways to make a map give the same save. Only the rules above
        // tell them apart.
        for seed: UInt32 in [0, 42, 3_733_755_443, .max] {
            let town = try Town(start: .seed(seed), name: "Land", sandbox: false)
            precondition(town.game.save() == Game.generated(seed: seed).save())
        }
        let relaunched = Session(store: store)
        relaunched.load(.resume)
        await relaunched.waitForInput()
        let again = await relaunched.townProgress()?.card?.guide.isEmpty == false
        precondition(again)

        let river = await enter(.new(.classic(.river), name: "River"))
        let hamlet = await enter(.new(.classic(.hamlet), name: "Hamlet"))
        precondition(!river && !hamlet)
        let slot = await enter(.slot(id))
        precondition(slot)

        // Import a file from the web game, and restore it from the cloud.
        let file = root.appendingPathComponent("transfer.json")
        try Data(towns.first.utf8).write(to: file)
        let imported = await enter(.file(file))
        precondition(imported)
        let backup = cloud.history.first { $0.details.title == "Numbered" }!
        session.load(.new(.classic(.peak), name: "Peak"))
        await settle()
        cloud.restore(backup, session: session) {}
        await settle()
        session.playing = false
        let restored = await numbered()
        precondition(restored && session.slots[0].title == "Numbered")

        // A copy keeps the rules. Free build does too, but all tools and the
        // sandbox turn them off, and leaving the sandbox brings them back.
        session.saveCopy("Copy")
        await settle()
        let copy = await enter(.slot(session.slots[1].id))
        precondition(copy && session.slots[0].title == "Copy")
        session.setFreeBuild(true)
        await settle()
        let free = await numbered()
        precondition(free && (try? store.resume()?.game.generatedPlay()) == true)
        session.setFreeBuild(false)
        await settle()
        let sandbox = await enter(.sandbox)
        let returned = await enter(.exitSandbox)
        precondition(!sandbox && returned)
        let tools = await enter(.allTools(name: "Tools", freeBuild: false))
        precondition(!tools && (try? store.resume()?.game.generatedPlay()) == false)
        _ = await enter(.slot(id))
        let unlimited = await enter(.unlimited)
        precondition(!unlimited && (try? store.resume()?.game.generatedPlay()) == false)
        session.stopDrawing()

        // Starting again after a town that would not open.
        let damaged = root.appendingPathComponent(session.slots[0].file.uuidString + ".json")
        try Data("damaged".utf8).write(to: damaged)
        let recovery = Session(store: store)
        recovery.load(.resume)
        await recovery.waitForInput()
        precondition(recovery.map == nil && recovery.error != nil)
        recovery.error = nil
        recovery.load(.slot(id))
        await recovery.waitForInput()
        let recovered = await recovery.townProgress()?.card?.guide.isEmpty == false
        precondition(recovered && recovery.error == nil)

        // Play each town on, so the web game can compare what the rules did.
        var played: [String: String] = [:]
        let parts = [("first", towns.first), ("midnight", towns.midnight), ("second", towns.second),
                     ("shift", towns.shift), ("queue", towns.queue)]
        for (part, text) in parts {
            let town = try Town(id: UUID(), data: Data(text.utf8))
            precondition(town.game.generatedPlay())
            _ = town.game.advance(steps: 1000)
            played[part] = String(decoding: try town.export(), as: UTF8.self)
        }
        try JSONEncoder().encode(played).write(to: URL(fileURLWithPath: output + ".goals.json"))
    }
}
