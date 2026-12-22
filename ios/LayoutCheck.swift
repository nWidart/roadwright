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
    precondition(choices.first { $0.turn == 1 }!.hint.contains("on the road"))
    precondition(Session.openRoadGroup(4, level: 1) == 4)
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
    session.redo()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads == edited && session.status!.budget == budget - cost)
    session.undo()
    await session.waitForInput()
    // Changing tools discards an unconfirmed build or removal.
    session.touch(dry, ended: true)
    await session.waitForInput()
    precondition(session.layout.canBuild)
    session.removeRoads()
    session.buildLayout()
    session.touch(Stroke(CGPoint(x: 130, y: 400), zoom: 1), ended: true)
    await session.waitForInput()
    precondition(session.layout.preview == nil && session.removal != nil)
    session.chooseLayout(choices[0])
    session.removeSelectedRoad()
    await session.waitForInput()
    precondition(session.removal == nil && session.map!.snapshot.roads == before && session.canRedo)
    session.load(.allTools(name: "All tools", freeBuild: false))
    await session.waitForInput()
    // A layout must never inherit Upgrade or leave a pin for Reshape.
    session.street(Session.roads[1], mode: .upgrade)
    session.chooseLayout(choices[0])
    session.touch(dry, ended: true)
    await session.waitForInput()
    precondition(session.roadMode == .draw && session.layout.canBuild)
    session.street(mode: .reshape)
    session.buildLayout()
    session.touch(Stroke(CGPoint(x: 130, y: 400), zoom: 1), ended: true)
    await session.waitForInput()
    precondition(session.layout.preview == nil && session.roadPin != nil)
    session.chooseLayout(choices[4])
    await session.waitForInput()
    precondition(session.roadPin == nil && session.map!.snapshot.roads == before)
    var hillside = Stroke(CGPoint(x: 600, y: -400), zoom: 1)
    hillside.move(CGPoint(x: 700, y: -338))
    session.touch(hillside, ended: true)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.note.contains("water"))

    // The unlocked copy keeps its original budget. On clear land a
    // diamond fits, but the four loops of a cloverleaf cost too much.
    var turn = Stroke(CGPoint(x: 600, y: 350), zoom: 1)
    turn.move(CGPoint(x: 700, y: 412))
    precondition(LayoutSite(choices[0], turn).point == turn.point)
    session.touch(turn, ended: true)
    await session.waitForInput()
    precondition(!session.layout.canBuild && session.layout.preview!.cost > budget)
    session.chooseLayout(choices[3])
    session.touch(Stroke(turn.origin, zoom: 1), ended: true)
    await session.waitForInput()
    precondition(session.layout.site?.degrees == 0)
    session.touch(turn, ended: true)
    session.touch(Stroke(CGPoint(x: 610, y: 350), zoom: 1), ended: true)
    await session.waitForInput()
    precondition(session.layout.site?.degrees == 32)
    session.rotateInterchange(by: -1)
    await session.waitForInput()
    session.touch(Stroke(turn.origin, zoom: 1), ended: true)
    await session.waitForInput()
    let diamond = session.layout.preview!
    precondition(session.layout.canBuild && diamond.note == "31°" && !diamond.roads.isEmpty)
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

// The diverging diamond comes after the other interchanges, with the turn
// lanes still last. On dry land it builds with lights and dashed guides at
// its two crossovers, and one Undo takes it all back.
@MainActor
func checkDivergingDiamond(input: Data, directory: URL) async throws {
    let store = TownStore(directory: directory)
    _ = try store.add(input)
    let session = Session(store: store)
    session.load(.resume)
    await session.waitForInput()
    session.load(.allTools(name: "Diverging diamond", freeBuild: true))
    await session.waitForInput()
    let ddi = Session.layouts.last { $0.group == 1 }!
    precondition(ddi.name == "Diverging diamond" && ddi.level == 5)
    precondition(Session.layouts.filter { $0.index > ddi.index }.map(\.turn) == [0, 1])
    let before = session.map!.snapshot.roads
    let lamps = { session.status!.lamps.count / JunctionControl.stride }
    // The guides through a crossover are short dashed lines of kind 0, as
    // every centre line is, so only short ones beside a light count.
    let guides = {
        let lights = session.status!.lamps
        let spots = stride(from: 0, to: lights.count, by: JunctionControl.stride)
            .map { JunctionControl(lights, at: $0).point }
        var count = 0
        session.map!.snapshot.markings.eachLine(2) { head, points in
            let bounds = points.bounds
            if head[0] == 0 && max(bounds.width, bounds.height) < 50
                && spots.contains(where: { bounds.insetBy(dx: -11, dy: -11).contains($0) }) { count += 1 }
        }
        return count
    }
    let (paint, lit) = (guides(), lamps())

    session.chooseLayout(ddi)
    var site = Stroke(CGPoint(x: -300, y: 350), zoom: 1)
    site.move(CGPoint(x: -200, y: 350))
    session.touch(site, ended: true)
    await session.waitForInput()
    let preview = session.layout.preview!
    precondition(session.layout.canBuild && preview.note == "0°" && !preview.roads.isEmpty, preview.note)
    session.buildLayout()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads != before)
    // Two crossovers, each with a light on both of its ways in.
    precondition(lamps() >= lit + 4 && guides() > paint)
    session.undo()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads == before && lamps() == lit && guides() == paint)
}
