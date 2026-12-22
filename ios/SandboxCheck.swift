import Foundation

extension Check {
    @MainActor
    static func checkSandbox(root: URL, input: Data, output: String) async throws {
        let store = TownStore(directory: root)
        let original = try store.add(input)
        let session = Session(store: store)
        precondition(!session.hasFreeBuild, "Settings offers Free build without a town")
        session.load(.resume)
        await session.waitForInput()
        precondition(session.hasFreeBuild)
        let slot = session.slots[0]
        session.setFreeBuild(true)
        await session.waitForInput()
        let free = try store.resume()!
        precondition(free.game.progression().freeBuild && free.game.progression().mission != nil)
        precondition(session.status?.freeBuild == true && session.status?.level == 1)
        precondition(session.visibleLevel == 1)
        let bytes = try store.raw(original.id)
        session.saveCopy("  River copy  ")
        await session.waitForInput()
        let copy = session.slots[1]
        precondition(session.slots.suggestedName("River", copy: true) == "River copy 2")
        let long = session.slots.suggestedName(String(repeating: "🚘", count: 24), copy: true)
        precondition(long.utf16.count <= Town.nameLimit && long.hasSuffix(" copy"))
        precondition(copy.id != original.id && copy.title == "River copy" && copy.backup == nil)
        precondition(session.slots.first == slot && (try? store.raw(original.id)) == bytes)
        try store.raw(copy.id).write(to: URL(fileURLWithPath: output + ".copy.json"))
        for bad in [" ", " river COPY ", String(repeating: "🚘", count: 25)] {
            session.saveCopy(bad)
            await session.waitForInput()
            precondition(session.error != nil && session.slots == [slot, copy])
            session.error = nil
        }
        session.setFreeBuild(false)
        await session.waitForInput()
        precondition((try? store.resume()?.game.progression().freeBuild) == false)
        session.street()
        for x in [137, 370] {
            session.touch(Stroke(CGPoint(x: x, y: 400), zoom: 1.05), ended: true)
        }
        await session.waitForInput()
        precondition(session.canUndo && session.status?.budget == 2760)
        session.stopDrawing()
        let view = Camera(x: 150, y: 300, zoom: 2)
        session.camera = view
        session.saveCamera()
        precondition(session.cameraSave != nil)

        // If saving the original fails, keep playing it. Retry after recovering the index.
        let index = root.appendingPathComponent("towns.json")
        let contents = try Data(contentsOf: index)
        try Data("[]".utf8).write(to: index)
        session.load(.sandbox)
        await session.waitForInput()
        precondition(!session.sandbox && session.canUndo && session.error != nil)
        session.error = nil
        try contents.write(to: index)
        session.load(.sandbox)
        await session.waitForInput()
        let before = try store.raw(original.id)
        precondition(session.sandbox && session.status?.freeBuild == true && session.camera == nil)
        precondition(!session.hasFreeBuild, "Settings offers Free build in the sandbox")
        precondition(session.cameraSave == nil)
        session.camera = view
        session.saveCamera()
        precondition(session.cameraSave == nil)
        precondition(session.map?.roads.count == 2 && !session.canUndo)
        let report = await session.townProgress()
        precondition(report?.mission == nil && session.choices.first?.remaining == nil)
        precondition(session.map?.snapshot.unlockable.isEmpty == true)
        precondition((try? store.resume()?.camera) == view)

        session.setFreeBuild(false)
        session.saveCopy("Leak")
        session.rename("Leak")
        session.load(.allTools(name: "All tools", freeBuild: false))
        session.load(.slot(copy.id))
        session.save()
        await session.waitForInput()
        precondition(session.sandbox && session.slots == [slot, copy] && session.status?.freeBuild == true)
        session.load(.exitSandbox)
        await session.waitForInput()
        precondition(!session.sandbox && session.hasFreeBuild && session.camera == view && session.canUndo)
        precondition(session.status?.budget == 2760 && session.status?.freeBuild == false)
        precondition((try? store.raw(original.id)) == before)
        precondition((try? store.slots()) == [slot, copy])
        session.deleteLocal(slot)
        await session.waitForInput()
        precondition((try? store.resume()?.id) == original.id && session.slots.count == 2)
        session.error = nil
        // A bad file path must leave the slot recoverable and the original intact.
        let path = root.appendingPathComponent(copy.file.uuidString + ".json")
        let copyData = try Data(contentsOf: path)
        try FileManager.default.removeItem(at: path)
        try FileManager.default.createDirectory(at: path, withIntermediateDirectories: false)
        session.deleteLocal(copy)
        await session.waitForInput()
        precondition(session.error != nil && (try? store.slots()) == [slot, copy])
        session.error = nil
        try FileManager.default.removeItem(at: path)
        try copyData.write(to: path)
        session.load(.slot(copy.id))
        await session.waitForInput()
        precondition(session.status?.freeBuild == true && session.status?.budget == 3000)
        precondition((try? store.deleteLocal(copy)) == nil)
        session.rename("Renamed")
        await session.waitForInput()
        let renamed = session.slots[0]
        session.load(.new(.seed(42), name: ""))
        await session.waitForInput()
        precondition(session.status?.freeBuild == false)
        precondition((try? store.deleteLocal(copy)) == nil)
        session.deleteLocal(renamed)
        await session.waitForInput()
        precondition(!FileManager.default.fileExists(atPath: root.appendingPathComponent(renamed.file.uuidString + ".json").path))
        precondition((try? store.raw(original.id)) == before)
        let campaign = session.slots[0]
        let campaignData = try store.raw(campaign.id)
        session.load(.allTools(name: "  Practice  ", freeBuild: true))
        await session.waitForInput()
        let practice = session.slots[0]
        precondition(practice.id != campaign.id && practice.title == "Practice")
        precondition(session.status?.freeBuild == true && session.status?.level == 5)
        precondition(!session.sandbox && session.saved)
        let reopened = try store.resume()!
        precondition(reopened.id == practice.id && reopened.game.progression().freeBuild)
        precondition(reopened.game.progression().mission == nil)
        session.load(.slot(campaign.id))
        await session.waitForInput()
        session.load(.allTools(name: "practice", freeBuild: true))
        await session.waitForInput()
        precondition(session.error != nil && session.slots.first == campaign)
        session.error = nil
        precondition(session.status?.freeBuild == false && session.status?.level == 1)
        precondition((try? store.raw(campaign.id)) == campaignData)
        session.load(.slot(practice.id))
        await session.waitForInput()
        precondition(session.status?.freeBuild == true && session.status?.level == 5)
        session.load(.slot(campaign.id))
        await session.waitForInput()
        session.load(.sandbox)
        await session.waitForInput()
        precondition(session.visibleLevel == nil)
        precondition(session.map?.snapshot.terrain == Game(seed: 42).map().terrain)
        precondition(session.error == nil && session.sandbox)
    }

    @MainActor
    static func checkCopySync(root: URL) async throws {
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
        cloud.signIn(session) { _ in "example" }
        await settle()
        session.load(.new(.classic(.river), name: "West"))
        await settle()
        let original = session.slots[0]
        let bytes = try store.raw(original.id)
        await server.setOffline(true)
        // A copy includes the live view even when autosave has not recorded it.
        session.camera = Camera(x: 25, y: 120, zoom: 3)
        session.saveCopy("East")
        await settle()
        let pending = session.slots[1]
        precondition(pending.pending(for: server.owner) && cloud.notice != nil)
        precondition(pending.backup?.id != original.backup?.id && pending.backup?.revision != original.backup?.revision)
        let east = try Town(id: pending.id, data: store.raw(pending.id))
        precondition(east.camera == session.camera && (try? store.raw(original.id)) == bytes)
        session.camera = nil

        // Removing a pending copy also drops its upload. A late receipt cannot bring it back.
        session.saveCopy("Temporary")
        await settle()
        let temporary = session.slots[1]
        precondition((try? store.upload(temporary, owner: server.owner)) != nil)
        session.deleteLocal(temporary)
        session.confirm(temporary)
        await settle()
        precondition((try? store.upload(temporary, owner: server.owner)) == nil)
        precondition(session.slots == [original, pending])
        await server.setOffline(false)
        cloud.sync(session)
        await settle()
        precondition(!session.slots[1].pending(for: server.owner) && cloud.history.count == 2)
        let history = cloud.history.map(\.id)
        session.load(.sandbox)
        await settle()
        session.playing = true
        await session.play { deadline in
            if session.status!.tick >= 100 { session.playing = false }
            return deadline + .seconds(1)
        }
        session.save()
        await settle()
        precondition(session.status!.tick == 100 && session.sandbox)
        precondition((try? store.raw(original.id)) == bytes && session.slots[0] == original)
        session.load(.exitSandbox)
        await settle()
        precondition(session.status!.tick == 0)
        session.deleteLocal(session.slots[1])
        cloud.sync(session)
        await settle()
        precondition(session.slots == [original] && cloud.history.map(\.id) == history)
        precondition(!FileManager.default.fileExists(atPath: root.appendingPathComponent(pending.file.uuidString + ".json").path))
        cloud.restore(cloud.history[0], session: session) {}
        await settle()
        precondition(session.slots[0].title == "East" && session.slots[0].backup == nil)
        precondition(session.slots[0].id != pending.id && session.slots[1] == original)
        precondition(session.camera == east.camera)
    }
}
