import Combine
import CoreGraphics
import Foundation

extension Check {
    // Follow the guide of a numbered map from the empty map to a follow. Then
    // read the report of a day with a queue.
    @MainActor
    static func checkGoals(root: URL, input: String) async throws {
        let towns = try NumberedTowns(input: input)
        let session = Session(store: TownStore(directory: root))
        let phone = CGSize(width: 402, height: 874)

        session.load(.new(.seed(3_733_755_443), name: "Goals"))
        await session.waitForInput()
        var map = session.map!
        let empty = await session.townProgress()!
        precondition(empty.numbered && empty.mapHint == nil && !empty.card!.summary.isEmpty)
        guard case .preview(let label, let joined, _) = empty.card!.guide.last,
              case .buttons(let first) = empty.card!.guide.first else { preconditionFailure("No street to draw") }
        precondition(label == "Preview a street" && joined == "Join the two circles with a street")

        // The sketch opens the street tool, in view, and changes nothing.
        let budget = session.status!.budget
        let sketched = await session.sketchStreet(joined, on: map, in: phone)
        await session.waitForInput()
        let street = session.sketchedStreet!
        precondition(sketched && session.bar == .street && session.roadMode == .draw && !session.canUndo)
        precondition(street.length == 350 && street.label == "350 m · $350 · Hide preview")
        let camera = session.camera!
        precondition(CGFloat(street.length) * camera.zoom <= phone.width - 60)
        precondition(camera.x == Double((street.fromX + street.toX) / 2) && session.status!.budget == budget)
        checkSketchDrawing(street)
        session.stopDrawing()
        precondition(session.sketchedStreet == street)
        session.foldGuide(true)
        precondition(session.sketchedStreet == nil && session.goalHelp.folded)
        session.foldGuide(false)

        // Drawing the street takes the sketch away.
        let again = await session.sketchStreet(joined, on: map, in: phone)
        precondition(again)
        for end in street.ends { session.touch(Stroke(end, zoom: 1), ended: true) }
        await session.waitForInput()
        precondition(session.canUndo && session.sketchedStreet == nil && session.map !== map)
        session.stopDrawing()
        let stale = await session.follow(first[0].step, on: map)
        precondition(!stale && session.bar == .play)
        map = session.map!

        // The next step picks the right model in the building tool.
        guard case .buttons(let home) = (await session.townProgress())!.card!.guide.first
        else { preconditionFailure("No home to place") }
        let placing = await session.follow(home[0].step, on: map)
        precondition(placing && session.buildingTool == .place(0))
        session.stopDrawing()

        // Follow the worker who waits for a shift, then run the clock fast.
        session.load(.restore(Data(towns.first.utf8)))
        await session.waitForInput()
        session.playing = false
        map = session.map!
        let card = await session.townProgress()!.card!
        let actions = card.guide.flatMap { item -> [GuideAction] in
            switch item {
            case .buttons(let actions), .stops(let actions): actions
            default: []
            }
        }
        precondition(card.guide.count == card.shortGuide.count + 1)
        precondition(actions.map(\.label).filter { ["Home", "Job", "Follow worker", "Run fast"].contains($0) }.count == 4)
        let worker = actions.first { $0.label == "Follow worker" }!
        let followed = await session.follow(worker.step, on: map)
        precondition(followed && session.inspector.following && !session.inspector.expanded)
        session.dismissInspection()
        let people = await session.follow(actions.first { $0.label == "Home" }!.step, on: map)
        await session.waitForInput()
        precondition(people && session.inspector.people && session.inspector.expanded)
        precondition(session.inspector.detail?.building?.kind == "home")
        session.dismissInspection()
        let running = await session.follow(actions.first { $0.label == "Run fast" }!.step, on: map)
        precondition(running && session.playing && session.speed == .fast)

        try await checkGuideRefresh(session, ends: street.ends)
        try await checkShiftHint(session, town: towns.shift)
        try await checkRepairBanner(session, town: towns.second)
        try await checkLevelAtMidnight(session, town: towns.midnight)

        // The advice on the longest queue leads to the lanes of its junction.
        session.load(.restore(Data(towns.queue.utf8)))
        await session.waitForInput()
        await play(session, for: 60)
        let advice = await session.queueAdvice()!
        precondition(!advice.title.isEmpty && advice.detail.hasPrefix("At ") && !advice.idea.isEmpty)
        await checkReadings(session)
        let lanes = await session.reviewQueue(advice, on: session.map!, lanes: true)
        await session.waitForInput()
        precondition(lanes && session.junction.panel?.node == advice.node && session.junction.lanesFirst)
        session.stopDrawing()

        // At midnight the card names the queue and leads to the road report.
        await play(session, for: 2600) { session.daily != nil }
        let notice = session.daily!
        precondition(notice.report.paid.contains("Operating result") && notice.report.paid.contains("deliveries"))
        precondition(notice.note(at: nil)?.link == .roadReport && session.followDay(notice))
        let report = await session.roadReport()!
        precondition(report.repair == nil && report.counts.isEmpty && report.loads.hasSuffix("loads delivered last day."))
        let queue = report.queues.first { $0.label.hasPrefix("Last rush") }!
        precondition(queue.label.hasSuffix("Open lanes"))
        // The kind finds the queue again, whatever the label says.
        var reworded = queue
        reworded.label = "Another language"
        let opened = await session.review(reworded, on: session.map!)
        await session.waitForInput()
        precondition(opened && session.junction.panel?.node == queue.node && session.junction.lanesFirst)
        session.stopDrawing()
        let notes = try await session.accounts().notes!
        precondition(!notes.days.last!.comparison.isEmpty && !notes.days.last!.attendance.isEmpty)
        await checkQueueReview(session, town: towns.queue)
    }

    // The town makes a new map when a home grows and when it levels up. The
    // queue in the overview stays until the player edits something.
    @MainActor
    private static func checkQueueReview(_ session: Session, town: String) async {
        session.load(.restore(Data(town.utf8)))
        await session.waitForInput()
        await play(session, for: 60)
        let map = session.map!
        var queue = QueueReview()
        precondition(queue.unread)
        queue.set(await session.queueAdvice()!, on: map)
        await play(session, for: 6000) { session.map !== map }
        precondition(session.map !== map, "No home grew")
        precondition(!queue.unread && queue.current(on: session.map) != nil, "Growth takes the queue away")
        session.setFreeBuild(true)
        await session.waitForInput()
        precondition(queue.current(on: session.map) == nil, "An edit leaves the queue of before")
    }

    // A number of the overview shows its layer and closes the menu. The same
    // number hides it again.
    @MainActor
    private static func checkReadings(_ session: Session) async {
        let glance = await session.townGlance()!
        precondition(glance.vitals.map(\.title) == ["Happiness", "Average trip", "On the road", "Jobs filled"])
        precondition(glance.vitals.map { MapLayer($0.layer) } == [.mood, .flow, .usage, .access])
        precondition(glance.growth == nil && glance.lastDay != nil)
        let map = session.map!
        for vital in glance.vitals {
            session.toggleMenu()
            precondition(session.show(vital, on: map) && session.bar == .play)
            await session.waitForInput()
            precondition(session.overlay?.layer == MapLayer(vital.layer))
        }
        session.toggleMenu()
        precondition(session.show(glance.vitals[3], on: map))
        await session.waitForInput()
        precondition(session.overlay == nil && session.bar == .play)
        // A drawn road needs the map, so the number does nothing.
        session.street()
        precondition(!session.show(glance.vitals[0], on: map))
        session.stopDrawing()
        await session.waitForInput()
        precondition(session.overlay == nil)
    }

    // Play on until `done`, or for `ticks` steps. A level-up window would hold
    // the clock.
    @MainActor
    private static func play(_ session: Session, at speed: Playback.Speed = .fastest, for ticks: UInt64,
                             until done: () -> Bool = { false }) async {
        let start = session.status!.tick
        session.reward = nil
        session.play(at: speed)
        await session.play { deadline in
            session.reward = nil
            if done() || session.status!.tick >= start + ticks { session.playing = false }
            return deadline + .milliseconds(100)
        }
    }

    // An edit gives a new map while the clock stands still, so the moment
    // changes. The guide on the map reads its card again when the moment does.
    // That last part is in MapGuide, a view that these checks do not build:
    // look at it in the app.
    @MainActor
    private static func checkGuideRefresh(_ session: Session, ends: [CGPoint]) async throws {
        session.load(.new(.seed(3_733_755_443), name: "Paused"))
        await session.waitForInput()
        let empty = session.guideMoment!
        session.street()
        for end in ends { session.touch(Stroke(end, zoom: 1), ended: true) }
        await session.waitForInput()
        session.stopDrawing()
        let drawn = session.guideMoment!
        session.undo()
        await session.waitForInput()
        let undone = session.guideMoment!
        session.redo()
        await session.waitForInput()
        let redone = session.guideMoment!
        precondition(session.status!.tick == 0 && empty != drawn && drawn != undone && undone != redone)
        session.setFreeBuild(true)
        await session.waitForInput()
        precondition(session.guideMoment != redone)
    }

    // From level 5 the card names a workplace where people miss the start of
    // their shift again and again, and leads to the people there.
    @MainActor
    private static func checkShiftHint(_ session: Session, town: String) async throws {
        session.load(.restore(Data(town.utf8)))
        await session.waitForInput()
        session.playing = false
        func hint() async -> GoalRow? {
            await session.townProgress()!.card!.rows.first {
                if case .part(_, _, _, "Show workplace and workers") = $0 { true } else { false }
            }
        }
        let before = await hint()
        precondition(session.status!.level == 5 && before == nil)
        await play(session, at: .normal, for: 50)
        guard case .part(_, let label, let show?, _) = await hint() else { preconditionFailure("No shift hint") }
        precondition(label.contains("06:00 shift") && label.contains("missed two start deadlines"))
        let shown = await session.follow(show, on: session.map!)
        await session.waitForInput()
        precondition(shown && session.inspector.people && session.inspector.detail?.building != nil)
        session.dismissInspection()
    }

    // One step ends the day and brings a level. The day waits for the player
    // to close the window.
    @MainActor
    private static func checkLevelAtMidnight(_ session: Session, town: String) async throws {
        session.load(.restore(Data(town.utf8)))
        await session.waitForInput()
        precondition(session.status!.level == 1)
        let start = session.status!.tick
        session.play(at: .fastest)
        await session.play { deadline in
            if session.status!.tick > start + 100 { session.playing = false }
            return deadline
        }
        precondition(session.status!.tick == start + 60 && session.visibleReward?.title == "City Level 2")
        precondition(session.visibleDay == nil && !session.playing)
        session.reward = nil
        precondition(session.visibleDay?.report.day == 2, "A new level loses the day that ended with it")
        precondition(session.playing)
        session.playing = false
    }

    // Compare trips after a road edit, close the banner, and edit again.
    @MainActor
    private static func checkRepairBanner(_ session: Session, town: String) async throws {
        session.load(.restore(Data(town.utf8)))
        await session.waitForInput()
        session.playing = false
        // A day card hides the banner.
        func play(_ ticks: UInt64, until done: () -> Bool = { false }) async {
            await Self.play(session, for: ticks) {
                session.daily = nil
                return done()
            }
        }
        func edit(_ y: CGFloat) async {
            let before = session.map
            session.street()
            for x in [-400, -320] { session.touch(Stroke(CGPoint(x: CGFloat(x), y: y), zoom: 1), ended: true) }
            await session.waitForInput()
            session.stopDrawing()
            precondition(session.canUndo && session.map !== before)
        }
        // A save does not hold past trips. Let people make them first.
        await play(2400)
        await edit(-400)
        precondition(session.visibleCommutes == nil)
        await play(4800) { session.visibleCommutes != nil }
        precondition(session.visibleCommutes != nil)

        // Close the banner while a read of the same comparison runs. The
        // session sets the layer just before it asks for the comparison, so
        // this close lands before the answer does.
        session.showLayer(.flow)
        await session.waitForInput()
        let closing = session.$overlay.dropFirst().sink { _ in
            Task { @MainActor in session.commutes = .dismissed }
        }
        session.setFreeBuild(true)
        await session.waitForInput()
        closing.cancel()
        session.showLayer(nil)
        await session.waitForInput()
        precondition(session.visibleCommutes == nil, "A closed banner returns with a late read")
        await play(120)
        precondition(session.visibleCommutes == nil)

        // The people compared so far can all move away. That is no new edit.
        let homes = session.map!.snapshot.buildings
        for home in stride(from: 0, to: homes.count, by: 6) where homes[home + 3] == 0 {
            guard await session.roadReport()?.repair?.matched != 0 else { break }
            session.buildings(.remove)
            session.touch(Stroke(CGPoint(x: CGFloat(homes[home]), y: CGFloat(homes[home + 1])), zoom: 1), ended: true)
            await session.waitForInput()
            session.removeSelected()
            await session.waitForInput()
            session.stopDrawing()
        }
        let gone = await session.roadReport()!.repair!
        precondition(gone.matched == 0 && gone.missing >= 3)
        await play(4800) { session.visibleCommutes != nil }
        let others = await session.roadReport()!.repair!
        precondition(others.matched >= 3 && session.visibleCommutes == nil, "A closed banner returns without an edit")

        // The sandbox gives the same town back, with the same comparison.
        session.load(.sandbox)
        await session.waitForInput()
        session.load(.exitSandbox)
        await session.waitForInput()
        await play(120)
        precondition(session.visibleCommutes == nil, "A closed banner returns after the sandbox")

        await edit(-300)
        precondition(session.visibleCommutes == nil)
        await play(4800) { session.visibleCommutes != nil }
        session.reward = nil
        precondition(session.visibleCommutes != nil, "A closed banner never comes back")
    }

    private static func checkSketchDrawing(_ street: SuggestedStreet) {
        let ctx = CGContext(data: nil, width: 400, height: 40, bitsPerComponent: 8, bytesPerRow: 1600,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        street.draw(in: ctx, metre: 1, point: 1) {
            CGPoint(x: $0.x - CGFloat(street.fromX) + 25, y: $0.y - CGFloat(street.fromY) + 20)
        }
        let pixels = UnsafeRawBufferPointer(start: ctx.data, count: 1600 * 40)
        func alpha(_ x: Int) -> UInt8 { pixels[20 * 1600 + x * 4 + 3] }
        func red(_ x: Int) -> UInt8 { pixels[20 * 1600 + x * 4] }
        // White circles at both ends, then dashes of 12 m every 20 m.
        precondition(red(25) == 255 && red(375) == 255)
        precondition(alpha(71) > 150 && alpha(81) == 0 && alpha(91) > 150)
    }
}
