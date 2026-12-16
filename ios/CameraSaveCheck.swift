import Combine
import Foundation

extension Check {
    @MainActor
    static func checkCameraSaves(root: URL, input: Data) async throws {
        let store = TownStore(directory: root)
        let server = CloudServer()
        var account = server
        let cloud = CloudSaves(api: Supabase { try await account.respond($0) },
            credentials: LoginStore(read: { nil }, write: { _ in }))
        let session = Session(store: store, cloud: cloud)
        func settle() async {
            await session.waitForInput()
            await cloud.waitForSync()
            await session.waitForInput()
            precondition(session.error == nil && cloud.notice == nil)
        }
        let town = try store.add(input, owner: server.owner)
        session.load(.resume)
        await settle()
        cloud.signIn(session) { _ in "example" }
        await settle()
        let original = session.slots[0]
        let first = Camera(x: 70, y: 80, zoom: 2)
        let second = Camera(x: 120, y: 100, zoom: 3)
        func move(_ view: Camera) {
            session.camera = view
            session.saveCamera()
        }

        // A burst leaves the input queue free. The first deadline still saves the last view.
        move(first)
        let pending = session.cameraSave
        session.cancelTouch()
        await settle()
        precondition(!session.saved && session.slots[0] == original)
        move(second)
        precondition(pending != nil && session.cameraSave == pending)
        await pending?.value
        await settle()
        precondition(session.saved && session.slots[0].pending(for: server.owner))
        precondition((try? store.resume()?.camera) == second)
        let posts = await server.uploadCount()
        precondition(posts == 1)
        session.saveCamera()
        precondition(session.cameraSave == nil)

        // Explicit and background saves still flush and sync immediately.
        session.save()
        await settle()
        let synced = await server.uploadCount()
        precondition(synced == 2 && !session.slots[0].pending(for: server.owner))
        move(first)
        session.sceneActive = false
        session.save()
        await settle()
        precondition(session.saved && session.cameraSave == nil && (try? store.resume()?.camera) == first)
        precondition(!session.slots[0].pending(for: server.owner))
        session.sceneActive = true

        // A queued build includes the camera. Undo and export must each write their own state.
        session.street()
        session.touch(Stroke(CGPoint(x: 137, y: 400), zoom: 1.05), ended: true)
        session.touch(Stroke(CGPoint(x: 370, y: 400), zoom: 1.05), ended: true)
        move(second)
        await settle()
        let built = try store.resume()!
        precondition(session.canUndo && session.saved && session.cameraSave == nil)
        precondition(built.camera == second && built.game.advance(steps: 0).budget == 2760)
        move(first)
        session.undo()
        await settle()
        let undone = try store.resume()!
        precondition(session.canRedo && undone.camera == first && undone.game.advance(steps: 0).budget == 3000)
        move(second)
        session.export(town.id)
        await settle()
        let exported = try Town(id: town.id, data: session.document!.data)
        precondition(exported.camera == second && exported.game.save() == undone.game.save())

        // An older save must not clear a release that arrives after it took its snapshot.
        session.stopDrawing()
        await settle()
        move(first)
        let observation = session.$saved.dropFirst().first().sink { _ in move(second) }
        session.save()
        await settle()
        observation.cancel()
        precondition(!session.saved && session.cameraSave != nil && (try? store.resume()?.camera) == first)
        cloud.signOut()
        account = CloudServer()
        cloud.signIn(session) { _ in "example" }
        await settle()
        session.load(.new(.classic(.hamlet), name: "Other"))
        await settle()
        let old = try Town(id: town.id, data: store.raw(town.id))
        precondition(old.camera == second && session.slots[1].pending(for: server.owner))
        precondition(session.saved && session.camera == nil && session.cameraSave == nil)
        precondition(cloud.history.map(\.details.title) == ["Other"])

        // The regular checkpoint absorbs the pending view without forcing a sync.
        session.play(at: .fastest)
        await session.play { deadline in
            if session.status?.tick == 99 { move(second) }
            if session.status?.tick == 100 { throw CancellationError() }
            return deadline
        }
        session.playing = false
        await settle()
        let checkpoint = try store.resume()!
        precondition(checkpoint.camera == second && checkpoint.game.advance(steps: 0).tick == 100)
        precondition(session.saved && session.cameraSave == nil && session.slots[0].pending(for: account.owner))

        // Losing the index must leave the camera dirty and allow an explicit retry.
        let index = root.appendingPathComponent("towns.json")
        let data = try Data(contentsOf: index)
        try Data("broken".utf8).write(to: index)
        move(first)
        await session.cameraSave?.value
        await session.waitForInput()
        precondition(!session.saved && session.error != nil && session.cameraSave == nil)
        try data.write(to: index)
        session.error = nil
        session.save()
        await settle()
        precondition(session.saved && (try? store.resume()?.camera) == first)
    }
}
