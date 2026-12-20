import Foundation
import Security

extension Check {
    @MainActor
    static func checkCloud(root: URL, input: Data) async throws {
        let store = TownStore(directory: root)
        for status in [errSecItemNotFound, errSecMissingEntitlement, errSecInteractionNotAllowed, errSecSuccess] {
            let credentials = LoginStore(read: {
                try LoginStore.decode(status: status, data: Data())
            }, write: { _ in preconditionFailure("Startup must not write credentials") })
            let cloud = CloudSaves(credentials: credentials)
            cloud.start(Session(store: store, cloud: cloud))
            precondition(cloud.user == nil)
            precondition((cloud.notice == nil) == (status == errSecItemNotFound))
            precondition(cloud.canSignIn == (status != errSecMissingEntitlement))
            if status == errSecMissingEntitlement {
                precondition(cloud.notice?.contains("Keychain") == true)
            }
        }
        let alice = UUID(), bob = UUID()
        let old = try store.add(input)
        let fresh = try store.create(.classic(.hamlet), name: "Rivière", owner: alice)
        let initial = try store.slots()
        precondition(initial[1].backup == nil)
        let first = initial[0]
        precondition(first.pending(for: alice) && !first.pending(for: bob))
        let upload = try store.upload(first, owner: alice)!
        precondition(upload.details.title == "Rivière" && upload.details.format == saveVersion())
        precondition((try? store.upload(first, owner: bob)) == nil)
        precondition(upload.details.revision != fresh.id.uuidString.lowercased())
        // An edit, a relink or a stopped backup invalidates an in-flight receipt.
        let edited = try store.rename(fresh, to: "East")
        try store.confirm(first)
        let next = try store.slots()[0]
        precondition(next.pending(for: alice) && next.revision != first.revision)
        precondition((try? store.upload(first, owner: alice)) == nil)
        try store.confirm(next)
        try store.save(edited)
        let current = try store.slots()[0]
        precondition(!current.pending(for: alice))
        try store.setBackup(current.id, owner: bob, enabled: false)
        precondition((try? store.slots()[0].backup) == current.backup)
        try store.setBackup(current.id, owner: alice, enabled: false)
        try store.confirm(next)
        precondition((try? store.slots()[0].backup) == nil)
        precondition((try? store.resume()?.name) == "East")
        try store.setBackup(old.id, owner: alice, enabled: true)
        precondition((try? store.slots()[1].pending(for: alice)) == true)
        precondition((try? store.raw(old.id)) == input)
        let restored = try store.add(upload.body)
        precondition(restored.id != fresh.id && restored.name == "Rivière")
        precondition((try? store.slots()[0].backup) == nil)

        precondition(GoogleLogin.scheme == "com.playroadwright.dev")
        let login = GoogleLogin()
        let query = URLComponents(url: login.url, resolvingAgainstBaseURL: false)!.queryItems!
        precondition(query.contains(URLQueryItem(name: "redirect_to", value: GoogleLogin.callback)))
        precondition(query.contains(URLQueryItem(name: "code_challenge_method", value: "s256")))
        precondition(!login.url.absoluteString.contains(login.verifier))
        precondition(login.verifier != GoogleLogin().verifier)
        precondition(login.code(URL(string: GoogleLogin.callback + "?code=ok")!) == "ok")
        for invalid in ["https://example.com/?code=ok", "com.playroadwright.dev://auth/other?code=a",
                        GoogleLogin.callback + "?error=denied&code=ok", GoogleLogin.callback + "?code="] {
            precondition(login.code(URL(string: invalid)!) == nil)
        }
    }
}

extension Check {
    @MainActor
    static func checkSync(root: URL, input: Data) async throws {
        let store = TownStore(directory: root)
        let server = CloudServer()
        let old = try store.add(input)
        let api = Supabase { try await server.respond($0) }
        var token: Login?
        let credentials = LoginStore(read: { token }, write: { token = $0 })
        let cloud = CloudSaves(api: api, credentials: credentials)
        let session = Session(store: store, cloud: cloud)
        func settle() async {
            await session.waitForInput()
            await cloud.waitForSync()
            await session.waitForInput()
            precondition(session.error == nil)
        }
        session.load(.resume)
        await settle()
        cloud.signIn(session) { _ in throw CancellationError() }
        await settle()
        precondition(cloud.user == nil && cloud.notice == nil)
        cloud.signIn(session) { _ in "example" }
        await settle()
        precondition(token?.refresh_token == "rotated" && cloud.history.isEmpty)
        precondition(session.slots[0].backup == nil)
        await server.interruptNextUpload()
        session.setBackup(old.id, enabled: true)
        await settle()
        precondition(cloud.notice != nil && session.slots[0].pending(for: server.owner))
        cloud.sync(session)
        await settle()
        let attempts = await server.uploadCount()
        precondition(attempts == 1 && cloud.history.count == 1)
        precondition(cloud.notice == nil && !session.slots[0].pending(for: server.owner))
        session.load(.new(.classic(.river), name: "West"))
        await settle()
        for name in ["North", "South", "East"] {
            session.rename(name)
            await settle()
        }
        let rows = cloud.history
        precondition(rows.count == 4 && rows.prefix(3).map(\.details.title) == ["East", "South", "North"])
        precondition(rows[3].details.id != rows[0].details.id)
        let games = CloudGame.group(rows)
        precondition(games.count == 2 && games[0].latest.id == rows[0].id)
        precondition(games[0].earlier.map(\.id) == [rows[1].id, rows[2].id])
        precondition(games[1].earlier.isEmpty)
        let slots = session.slots
        cloud.restore(rows[1], session: session) { preconditionFailure("Left the library") }
        precondition(cloud.downloading == rows[1].id)
        cloud.cancelRestore()
        await settle()
        precondition(session.slots == slots && !session.playing && cloud.downloading == nil)
        await server.failNextDownload()
        cloud.restore(rows[0], session: session) { preconditionFailure("Failed download") }
        await settle()
        precondition(cloud.notice != nil && cloud.downloading == nil && session.slots == slots)
        session.play(at: .fastest)
        session.toggleMenu()
        cloud.restore(games[0].earlier[0], session: session) {}
        await settle()
        precondition(session.playing && session.speed == .normal && session.bar == .play)
        precondition(cloud.downloading == nil && !session.loading)
        precondition(session.slots.first?.title == "South" && session.slots.first?.backup == nil)
        precondition(Array(session.slots.dropFirst()) == slots && cloud.history.count == 4)
        session.playing = false
        session.load(.restore(Data("damaged".utf8)))
        await session.waitForInput()
        precondition(session.error != nil && !session.playing && session.slots.first?.title == "South")
        session.error = nil
        // Pending work on this phone remains tied to the account that created it.
        await server.interruptNextUpload()
        session.load(.new(.classic(.hamlet), name: "Pending"))
        await settle()
        precondition(session.slots[0].pending(for: server.owner))
        cloud.signOut()
        precondition(cloud.user == nil && token == nil && cloud.history.isEmpty)
        let otherServer = CloudServer()
        let other = CloudSaves(api: Supabase { try await otherServer.respond($0) }, credentials: credentials)
        let reopened = Session(store: store, cloud: other)
        reopened.load(.resume)
        await reopened.waitForInput()
        other.signIn(reopened) { _ in "example" }
        await other.waitForSync()
        let foreignPosts = await otherServer.uploadCount()
        precondition(foreignPosts == 0 && other.history.isEmpty)
        precondition(reopened.slots[0].pending(for: server.owner))
        precondition((try? store.slots().count) == 4)
    }
}
