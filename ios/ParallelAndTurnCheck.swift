import Foundation

@MainActor
func checkParallelAndTurns(input: Data, directory: URL) async throws {
    let store = TownStore(directory: directory)
    _ = try store.add(input)
    let session = Session(store: store)
    session.load(.resume)
    await session.waitForInput()

    func tap(_ x: CGFloat, _ y: CGFloat) {
        session.touch(Stroke(CGPoint(x: x, y: y), zoom: 2), ended: true)
    }

    func confirm() async throws {
        let before = session.map!.snapshot.roads
        let money = session.status!.budget
        let draft = session.layout.preview!
        precondition(session.layout.canBuild && draft.cost > 0, draft.note)
        session.buildLayout()
        session.buildLayout()
        await session.waitForInput()
        let after = session.map!.snapshot.roads
        let reopened = try store.resume()!
        precondition(session.saved && before != after && after == reopened.game.map().roads)
        precondition(session.status!.budget == money - draft.cost)
        session.undo()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads == before && session.status!.budget == money)
        session.redo()
        await session.waitForInput()
        precondition(session.map!.snapshot.roads == after && session.status!.budget == money - draft.cost)
    }

    // Open the empty tiles east of River crossing, keeping its budget.
    session.load(.allTools(name: "All tools", freeBuild: false))
    await session.waitForInput()
    session.street()
    tap(470, 680)
    tap(750, 680)
    await session.waitForInput()
    let baseline = session.map!.snapshot.roads
    session.street(mode: .parallel, spacing: 80)
    tap(1000, 1000)
    await session.waitForInput()
    precondition(!session.layout.canBuild && !session.layout.preview!.note.isEmpty)
    var stroke = Stroke(CGPoint(x: 590, y: 685), zoom: 2)
    session.touch(stroke, ended: false)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.roads.first!.points[1] == 760)
    stroke.move(CGPoint(x: 590, y: 675))
    session.touch(stroke, ended: true)
    await session.waitForInput()
    precondition(session.layout.canBuild && session.layout.preview!.roads.first!.points[1] == 600)
    session.backRoad()
    session.buildLayout()
    await session.waitForInput()
    precondition(session.layout.preview == nil && session.map!.snapshot.roads == baseline)
    tap(590, 675)
    await session.waitForInput()
    try await confirm()

    let turns = Session.layouts.filter { $0.group == 2 }
    precondition(turns.count == 2)
    session.chooseLayout(turns[0])
    tap(560, 640)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.note.contains("road"))
    tap(560, 681)
    await session.waitForInput()
    precondition(session.layout.preview!.lanes.count == 4)
    try await confirm()
    session.chooseLayout(turns[1])
    var arm = Stroke(CGPoint(x: 680, y: 676), zoom: 2)
    arm.move(CGPoint(x: 680, y: 684))
    session.touch(arm, ended: true)
    await session.waitForInput()
    precondition(session.layout.preview!.lanes.count == 2)
    try await confirm()
    let town = try store.resume()!
    try town.export().write(to: URL(fileURLWithPath: CommandLine.arguments[2] + ".parallel.json"))
    session.junctions()
    tap(680, 680)
    await session.waitForInput()
    precondition(session.junction.panel != nil && session.layout.preview == nil)
    let original = session.map!.snapshot.roads
    session.previewJunction(Session.layouts[0])
    await session.waitForInput()
    let ring = session.layout.preview!.ring!
    precondition(session.junction.panel == nil && ring.x == 680 && ring.y == 680)
    precondition(session.map!.snapshot.roads == original)
    session.junctions()
    tap(680, 680)
    await session.waitForInput()
    session.previewJunction(turns[0])
    await session.waitForInput()
    precondition(session.junction.panel == nil && session.layout.preview != nil)
    precondition(session.map!.snapshot.roads == original)
}
