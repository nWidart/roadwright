import Foundation

@MainActor
func checkRoadOptions(root: URL, input: Data, output: String) async throws {
    var options = RoadOptions()
    let tapEnd = Stroke(CGPoint(x: 80, y: 80), zoom: 2)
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
    precondition(!session.canElevate)
    session.load(.allTools(name: "All tools", freeBuild: false))
    await session.waitForInput()
    precondition(session.canElevate)
    session.street(Session.roads[3])
    await session.waitForInput()
    func tap(_ x: CGFloat) { session.touch(Stroke(CGPoint(x: x, y: 680), zoom: 2), ended: true) }
    tap(470)
    await session.waitForInput()
    session.options.flipped = true
    session.options.level = 1
    let money = session.status!.budget
    let next = Stroke(CGPoint(x: 550, y: 680), zoom: 2)
    session.touch(next, ended: false)
    await session.waitForInput()
    let ramp = session.preview!
    precondition(ramp.allowed && ramp.fromLevel == 0 && ramp.toLevel == 1, ramp.note)
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.preview == nil && session.start?.x == 470 && session.options.flipped)
    tap(550)
    tap(630)
    await session.waitForInput()
    precondition(session.start?.x == 630 && session.options.startLevel == 1 && session.options.continuing)
    precondition(Array(session.map!.snapshot.levels.suffix(4)) == [1, 0, 1, 1])
    precondition(session.map!.directions.allSatisfy { cos($0.angle) < 0 })
    session.undo()
    await session.waitForInput()
    precondition(session.start?.x == 550 && session.options.startLevel == 1 && session.options.flipped)
    precondition(session.status!.budget == money - ramp.cost)
    session.undo()
    await session.waitForInput()
    precondition(session.start?.x == 470 && session.options.startLevel == 0 && !session.options.continuing)
    session.redo()
    await session.waitForInput()
    precondition(session.start?.x == 550 && session.options.level == 1 && session.options.flipped)
    session.options.level = 2
    tap(630)
    await session.waitForInput()
    precondition(Array(session.map!.snapshot.levels.suffix(4)) == [1, 0, 2, 1])
    let decks = session.map!.decks
    precondition(decks.map { $0.roads.count } == [2, 1, 1])
    precondition(decks.map { $0.arrows.count } == [0, 1, 1])
    session.export(session.slots[0].id)
    await session.waitForInput()
    try session.document!.data.write(to: URL(fileURLWithPath: output + ".ramps.json"))
    session.backRoad()
    await session.waitForInput()
    precondition(session.start == nil && !session.options.flipped && !session.options.continuing)
    session.stopDrawing()
    await session.waitForInput()
    precondition(session.options.level == 0)
}
