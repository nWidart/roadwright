import Foundation

@MainActor
func checkLayouts(input: Data, directory: URL) async throws {
    let store = TownStore(directory: directory)
    _ = try store.add(input)
    let session = Session(store: store)
    session.load(.resume)
    await session.waitForInput()
    let before = session.map!.snapshot.roads
    let budget = session.status!.budget
    let choices = Session.layouts
    let dry = Stroke(CGPoint(x: 130, y: 230), zoom: 1)
    let wet = Stroke(CGPoint(x: 250, y: 400), zoom: 1)
    session.chooseLayout(choices[3])
    precondition(!session.drawing)
    session.street()
    session.touch(dry, ended: true)
    session.chooseLayout(choices[0])
    session.touch(wet, ended: true)
    await session.waitForInput()
    precondition(session.start == nil && session.layout.preview?.allowed == false)
    session.buildLayout()
    session.touch(dry, ended: false)
    await session.waitForInput()
    precondition(session.layout.preview?.allowed == true && !session.layout.canBuild)
    session.buildLayout()
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.layout.preview == nil && session.map!.snapshot.roads == before)
    session.touch(dry, ended: true)
    await session.waitForInput()
    precondition(session.layout.canBuild && session.status!.budget == budget)
    let cost = session.layout.preview!.cost
    session.buildLayout()
    session.buildLayout()
    await session.waitForInput()
    precondition(session.saved && session.status!.budget == budget - cost)
    let edited = session.map!.snapshot.roads
    let reopened = try store.resume()!
    precondition(edited != before && reopened.game.map().roads == edited)
    session.touch(dry, ended: true)
    session.undo()
    await session.waitForInput()
    precondition(session.layout.preview == nil && session.status!.budget == budget)
    precondition(session.map!.snapshot.roads == before && !session.canUndo)
    session.load(.allTools)
    await session.waitForInput()
    session.chooseLayout(choices[4])
    var hillside = Stroke(CGPoint(x: 600, y: -400), zoom: 1)
    hillside.move(CGPoint(x: 700, y: -338))
    session.touch(hillside, ended: true)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.note.contains("flat land"))

    // The unlocked copy keeps its original budget. On clear land a
    // diamond fits, but the four loops of a cloverleaf cost too much.
    var turn = Stroke(CGPoint(x: 600, y: 350), zoom: 1)
    turn.move(CGPoint(x: 700, y: 412))
    precondition(LayoutSite(choices[0], turn).point == turn.point)
    session.touch(turn, ended: true)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.cost > budget)
    session.chooseLayout(choices[3])
    session.touch(turn, ended: true)
    await session.waitForInput()
    let diamond = session.layout.preview!
    precondition(session.layout.canBuild && diamond.note == "30°" && !diamond.roads.isEmpty)
    session.buildLayout()
    await session.waitForInput()
    let placed = session.map!.snapshot.roads
    precondition(placed != before && session.status!.budget == budget - diamond.cost)
    session.load(.resume)
    await session.waitForInput()
    precondition(session.map!.snapshot.roads == placed && !session.canUndo)
    session.chooseLayout(choices[6])
    session.touch(turn, ended: true)
    session.stopDrawing()
    await session.waitForInput()
    precondition(session.layout.preview == nil && !session.drawing)
}
