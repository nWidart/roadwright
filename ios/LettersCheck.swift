import Foundation

private struct LetterTowns: Decodable {
    let before, nearly, free, full, said, thanked: String
    let quick, drives, pays: UInt32
    let most: Int
    let home, pin: CGPoint
}

extension Check {
    @MainActor
    static func checkLetters(store: TownStore, input: String) async throws {
        let data = try Data(contentsOf: URL(fileURLWithPath: input + ".letters"))
        let towns = try JSONDecoder().decode(LetterTowns.self, from: data)
        let session = Session(store: store)
        var heard = [GameCue]()
        session.cue = { heard.append($0) }
        func open(_ text: String) async throws {
            _ = try store.add(Data(text.utf8))
            session.load(.resume)
            await session.waitForInput()
            precondition(session.error == nil && session.letters.lastWriter == nil)
        }
        func play(_ steps: UInt64) async {
            let end = session.status!.tick + steps
            session.playing = true
            await session.play { deadline in
                if session.status!.tick == end { session.playing = false }
                return deadline
            }
            await session.waitForInput()
        }

        // These are the exact towns used for the browser checks.
        try await open(towns.before)
        precondition(session.letters.open.isEmpty)
        await play(200)
        precondition(session.letters.open.first?.said == towns.said)
        precondition(heard.filter { $0 == .letter }.count == 1)
        heard.removeAll()

        try await open(towns.full)
        let all = session.letters.open
        // The letters of a town that opens are not news.
        precondition(all.count == towns.most && !heard.contains(.letter))
        for letter in all + [all[0]] {
            session.toggleMenu()
            session.nextLetter()
            await session.waitForInput()
            precondition(session.bar == .play && session.inspector.expanded)
            precondition(session.inspector.detail?.frame.writer == letter.writer)
            precondition(session.camera!.x == letter.pin.x && session.camera!.y == letter.pin.y)
        }
        let first = all[0]
        session.showLetterHome(first)
        await session.waitForInput()
        let home = session.inspector.detail!.building!
        // The building report prints Float coordinates as JSON decimals.
        precondition(Float(home.at.x) == first.homeX && Float(home.at.y) == first.homeY)
        precondition(home.people.contains { $0.id == first.writer && $0.letter })
        session.inspectPerson(first.writer)
        await session.waitForInput()
        precondition(session.selectedLetter?.writer == first.writer)

        // The next button also works when we found a writer in a household.
        session.showLetterHome(all[1])
        await session.waitForInput()
        session.inspectPerson(all[1].writer)
        await session.waitForInput()
        session.nextLetter()
        await session.waitForInput()
        precondition(session.selectedLetter?.writer == all[2].writer)

        for zoom in [0.25, 4.0] {
            let camera = Camera(x: first.pin.x, y: first.pin.y, zoom: zoom)
            let center = CGPoint(x: 180, y: 320)
            let tap = CGPoint(x: 180, y: 298)
            let view = OrbitCamera(camera: camera, angle: .pi / 2, elevation: 0.44)
            let pin = view.project(all[1].pin, center: center)
            let rotated = CGPoint(x: pin.x, y: pin.y - 22)
            precondition(session.letters.hit(rotated) { view.project($0.point, center: center) } != nil)
            let tip = LetterMark.envelope(all[1]).tip(camera: camera, center: center)
            precondition(camera.world(tip, center: center) == all[1].pin)
            precondition(session.letters.hit(tap, camera: camera, center: center) != nil)
            precondition(session.letters.hit(CGPoint(x: -5000, y: -5000), camera: camera, center: center) == nil)
        }
        let budget = session.status!.budget
        session.buildings(.remove)
        session.touch(Stroke(first.home, zoom: 2), ended: true)
        await session.waitForInput()
        session.removeSelected()
        await session.waitForInput()
        precondition(!session.letters.open.contains { $0.writer == first.writer })
        precondition(session.letters.thanks.isEmpty && session.inspector.detail == nil)
        session.undo()
        await session.waitForInput()
        // Undo restores an empty home. Its former residents have left town.
        precondition(session.canRedo && session.status?.budget == budget)
        precondition(session.letters.open.map(\.writer) == all.dropFirst().map(\.writer))
        precondition(session.letters.thanks.isEmpty)
        session.stopDrawing()
        session.showLetterHome(first)
        await session.waitForInput()
        precondition(session.inspector.detail?.building?.people.isEmpty == true)

        for free in [false, true] {
            try await open(free ? towns.free : towns.nearly)
            let letter = session.letters.open[0]
            precondition(letter.home == towns.home && letter.pin == towns.pin)
            precondition(letter.quick == towns.quick && letter.needed == towns.drives)
            let paid = free ? 0 : towns.pays
            precondition(letter.reward == paid)
            session.nextLetter()
            await session.waitForInput()
            precondition(session.inspector.detail!.frame.usual.count >= 4)
            await play(199)
            let before = session.status!
            heard.removeAll()
            await play(1)
            precondition(heard.filter { $0 == .thanks }.count == 1)
            let after = session.status!
            precondition(session.inspector.detail == nil && session.letters.open.isEmpty)
            precondition(after.budget - before.budget == Int32(paid))
            let mail = after.mail!
            precondition(mail.open.isEmpty && mail.thanks.count == 1)
            let heart = mail.thanks[0]
            precondition(heart.home == letter.home && heart.paid == paid && heart.said == towns.thanked)
            precondition(heart.left == 1)
            var letters = session.letters
            precondition((letters.fresh[heart.at] == nil) == free)
            letters.reading = heart
            letters.receive(mail, since: after.tick)
            precondition(letters.reading?.said == heart.said)
            session.save()
            await session.waitForInput()
            session.load(.resume)
            await session.waitForInput()
            precondition(session.letters.thanks.first?.said == towns.thanked)
            precondition(heard.filter { $0 == .thanks }.count == 1)
            precondition(session.letters.fresh.isEmpty && session.status?.budget == after.budget)
            session.readMark(.heart(session.letters.thanks[0]))
            precondition(session.letters.reading?.said == towns.thanked)
            precondition(session.camera?.x == heart.home.x && session.camera?.y == heart.home.y)
            session.street()
            precondition(session.letters.reading == nil)
            let restored = try store.resume()!.game
            precondition(restored.advance(steps: 0).budget == after.budget)
            _ = restored.advance(steps: 2399)
            precondition(restored.advance(steps: 0).mail!.thanks[0].left > 0)
            let expired = restored.advance(steps: 1).mail!
            precondition(expired.thanks.isEmpty)
            letters.receive(expired, since: after.tick)
            precondition(letters.reading == nil)
        }
    }
}
