import SwiftUI

// Measure the actual buttons, including disabled ones, without drawing to screen.
@MainActor
private func checkHistoryButtons(_ session: Session) {
    for size in [DynamicTypeSize.large, .accessibility5] {
        let navigation = HStack(spacing: 2) {
            ToolCaption(title: "Close", icon: "xmark").frame(width: 52, height: 48)
            HistoryButtons(session: session, labelled: true)
        }.buttonStyle(.plain).dynamicTypeSize(size)
        ImageRenderer(content: navigation).render { size, _ in
            precondition(size == CGSize(width: 144, height: 48), "Tool buttons moved: \(size)")
        }
        let buttons = HStack(spacing: 2) {
            HistoryButtons(session: session)
        }.buttonStyle(.plain).dynamicTypeSize(size)
        let renderer = ImageRenderer(content: buttons)
        renderer.render { size, _ in
            precondition(size == CGSize(width: 90, height: 44), "History buttons moved: \(size)")
        }
    }
}

@MainActor
func checkRoadOptions(root: URL, input: Data, output: String) async throws {
    let road: [Float] = [2, 30, 8, 0, 0, 100, 0]
    precondition(StreetPreview.parallelGap([100, 42, 0, 42], roads: road) == 42)
    precondition(StreetPreview.parallelGap([0, 42, 100, 55], roads: road) == nil)
    precondition(StreetPreview.parallelGap([110, 42, 200, 42], roads: road) == nil)
    var options = RoadOptions()
    let tapEnd = Stroke(CGPoint(x: 80, y: 80), zoom: 2)
    precondition(options.shape(tapEnd, from: .zero) == .automatic)
    options.smoothTaps = false
    precondition(options.shape(tapEnd, from: .zero) == .straight)
    options.shortTurn = true
    precondition(options.shape(tapEnd, from: .zero) == .follow)
    options.shortTurn = false
    options.holding = true
    options.radius = stepStreetRadius(radius: options.radius, up: true)
    precondition(options.settings.radius == 35 && options.shape(tapEnd, from: .zero) == .follow)
    var bowed = Stroke(.zero, zoom: 2)
    bowed.move(CGPoint(x: 40, y: 30))
    bowed.move(CGPoint(x: 80, y: 0))
    precondition(options.shape(bowed, from: .zero) == .follow)
    var corner = Stroke(CGPoint(x: 40, y: 30), zoom: 2)
    corner.move(CGPoint(x: 80, y: 0))
    precondition(options.shape(corner, from: .zero) == .bend(x: 40, y: 30))
    options.assisted = false
    precondition(options.settings.radius == nil && options.shape(tapEnd, from: .zero) == .straight)

    let session = Session(store: TownStore(directory: root))
    session.load(.restore(input))
    await session.waitForInput()
    precondition(!session.canElevate && !session.showsRoadHeights)
    session.chooseRoadHeight(1)
    await session.waitForInput()
    precondition(session.options.level == 0)
    session.load(.allTools(name: "All tools", freeBuild: false))
    await session.waitForInput()
    precondition(session.canElevate)
    await checkDirectDrawing(root: root.appendingPathComponent("Curves"), input: input)
    session.street(Session.roads[3])
    await session.waitForInput()
    func tap(_ x: CGFloat) { session.touch(Stroke(CGPoint(x: x, y: 680), zoom: 2), ended: true) }
    tap(470)
    await session.waitForInput()
    session.options.flipped = true
    precondition(session.showsRoadHeights)
    session.chooseRoadHeight(1)
    await session.waitForInput()
    precondition(session.options.startLevel == 0 && session.options.level == 1 && session.start?.x == 470)
    let money = session.status!.budget
    let steep = Stroke(CGPoint(x: 490, y: 680), zoom: 2)
    session.touch(steep, ended: true)
    await session.waitForInput()
    precondition(session.notice?.contains("40 m") == true && session.start?.x == 470 && !session.canUndo)
    let next = Stroke(CGPoint(x: 550, y: 680), zoom: 2)
    session.touch(next, ended: false)
    await session.waitForInput()
    let ramp = session.preview!
    precondition(ramp.allowed && ramp.fromLevel == 0 && ramp.toLevel == 1, ramp.note)
    precondition(ramp.summary.contains("Climb") && ramp.summary.contains("Level 1"))
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.preview == nil && session.start?.x == 470 && session.options.flipped)
    tap(550)
    tap(630)
    await session.waitForInput()
    checkHistoryButtons(session)
    precondition(session.start?.x == 630 && session.options.startLevel == 1 && session.options.continuing)
    precondition(Array(session.map!.snapshot.levels.suffix(4)) == [1, 0, 1, 1])
    precondition(session.map!.directions.allSatisfy { cos($0.angle) < 0 })
    session.undo()
    await session.waitForInput()
    checkHistoryButtons(session)
    precondition(session.start?.x == 550 && session.options.startLevel == 1 && session.options.flipped)
    precondition(session.status!.budget == money - ramp.cost)
    session.undo()
    await session.waitForInput()
    checkHistoryButtons(session)
    precondition(session.start?.x == 470 && session.options.startLevel == 0 && !session.options.continuing)
    precondition(session.options.level == 1, "Undo keeps the chosen destination level")
    session.touch(next, ended: false)
    await session.waitForInput()
    precondition(session.preview?.fromLevel == 0 && session.preview?.toLevel == 1)
    session.cancelTouch()
    session.redo()
    await session.waitForInput()
    checkHistoryButtons(session)
    precondition(session.start?.x == 550 && session.options.level == 1 && session.options.flipped)
    session.chooseRoadHeight(2)
    tap(630)
    await session.waitForInput()
    precondition(Array(session.map!.snapshot.levels.suffix(4)) == [1, 0, 2, 1])
    // Two ramps, each on the deck that it climbs to.
    precondition(session.map!.game!.raisedDecks().decks.map(\.level) == [1, 2])
    precondition(session.map!.directions.count == 2)
    session.export(session.slots[0].id)
    await session.waitForInput()
    try session.document!.data.write(to: URL(fileURLWithPath: output + ".ramps.json"))
    session.backRoad()
    await session.waitForInput()
    precondition(session.start == nil && !session.options.flipped && !session.options.continuing)
    session.stopDrawing()
    await session.waitForInput()
    precondition(session.options.level == 0 && !session.showsRoadHeights)
}

// Keep the curve history out of the byte-for-byte web ramp comparison.
@MainActor
private func checkDirectDrawing(root: URL, input: Data) async {
    let session = Session(store: TownStore(directory: root))
    session.load(.restore(input))
    await session.waitForInput()
    session.load(.allTools(name: "Curves", freeBuild: false))
    await session.waitForInput()
    session.street()
    await session.waitForInput()
    let a = CGPoint(x: 470, y: 680), b = CGPoint(x: 590, y: 680)
    var stroke = Stroke(a, zoom: 2)
    stroke.move(CGPoint(x: 530, y: 655))
    stroke.move(b)
    session.touch(stroke, ended: false)
    await session.waitForInput()
    let curve = session.preview!
    precondition(curve.allowed && curve.summary.contains("Bend") && curve.cost > 120, curve.note)
    precondition(session.start == nil && !session.canUndo)
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.start == nil && session.preview == nil && !session.canUndo)
    session.touch(stroke, ended: true)
    await session.waitForInput()
    precondition(session.start == curve.fingerEnd && session.canUndo)
    precondition(session.streetHint.contains("Continue"))
    let continuation = Stroke(CGPoint(x: 670, y: 710), zoom: 2)
    session.touch(continuation, ended: false)
    await session.waitForInput()
    let turn = session.preview!
    precondition(turn.allowed && turn.summary.contains("Bend"), turn.note)
    session.touch(continuation, ended: true)
    await session.waitForInput()
    precondition(session.start == turn.fingerEnd && session.canUndo)
    session.undo()
    await session.waitForInput()
    precondition(session.start == curve.fingerEnd)
    session.undo()
    await session.waitForInput()
    precondition(session.start == a && !session.canUndo)
    session.clearStart()
    stroke = Stroke(a, zoom: 2)
    stroke.placingPin = true
    stroke.move(b)
    session.touch(stroke, ended: true)
    await session.waitForInput()
    precondition(session.start == b && !session.canUndo)
    session.touch(Stroke(a, zoom: 2), ended: true)
    await session.waitForInput()
    precondition(session.options.continuing)
    let built = session.map!.snapshot.roads
    session.backRoad()
    session.touch(Stroke(CGPoint(x: 590, y: 590), zoom: 2), ended: true)
    await session.waitForInput()
    precondition(session.start?.y == 590 && !session.options.continuing)
    precondition(session.map!.snapshot.roads == built)
}
