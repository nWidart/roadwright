import Foundation

// A finger that slides along a road puts up a row. One that rests first aims
// a single building.
@MainActor
func checkBuildingRow(store: TownStore, input: Data) async throws {
    let session = Session(store: store)
    // The sandbox opens over a town, and has every building.
    session.load(.restore(input))
    await session.waitForInput()
    session.load(.sandbox)
    await session.waitForInput()
    precondition(session.sandbox && session.error == nil)
    session.playing = false
    let model = UInt32(session.choices.firstIndex { $0.kind == 0 && $0.available }!)
    // The sandbox starts with one street. Slide beside it.
    let street = session.map!.roads.max { $0.bounds.width + $0.bounds.height < $1.bounds.width + $1.bounds.height }!
    var ends: [CGPoint] = []
    street.path.applyWithBlock { ends.append($0.pointee.points[0]) }
    let from = ends.first!, to = ends.last!
    let side: CGFloat = -14
    let length = hypot(to.x - from.x, to.y - from.y)
    func beside(_ along: CGFloat) -> CGPoint {
        let part = along / length
        return CGPoint(x: from.x + (to.x - from.x) * part - (to.y - from.y) / length * side,
                       y: from.y + (to.y - from.y) * part + (to.x - from.x) / length * side)
    }
    precondition(length > 100)
    let before = session.map!.lots.count
    session.buildings(.place(model))

    // Rest, then move. Nothing goes up until the finger lifts.
    var aim = Stroke(beside(20), zoom: 1)
    aim.placingPin = true
    session.touch(aim, ended: false)
    aim.move(beside(length / 2))
    session.touch(aim, ended: false)
    await session.waitForInput()
    precondition(session.row == nil && session.map!.lots.count == before)
    precondition(session.site!.allowed && session.site!.placing!.chips.count > 1)
    session.cancelTouch()
    await session.waitForInput()
    precondition(session.map!.lots.count == before && session.site == nil)

    // Slide at once. The first one goes up where the finger came down.
    func slide(_ lift: Bool) async {
        var slide = Stroke(beside(20), zoom: 1)
        session.touch(slide, ended: false)
        for along in stride(from: 28, through: length - 10, by: 12) {
            slide.move(beside(along))
            session.touch(slide, ended: false)
        }
        await session.waitForInput()
        precondition(session.site == nil && session.row!.words.hasSuffix(" put up"))
        if lift { session.touch(slide, ended: true) } else { session.cancelTouch(navigating: true) }
        await session.waitForInput()
    }
    await slide(true)
    let up = session.map!.lots.count - before
    precondition(up > 1 && session.row == nil && session.rowBuilt == "\(up) buildings built")
    // The whole row is one step.
    session.undo()
    await session.waitForInput()
    precondition(session.map!.lots.count == before)
    // The second of two quick rows starts while Rust is still busy with the
    // first. Each keeps its own places and its own step.
    func sweep(_ from: CGFloat, _ to: CGFloat) -> Stroke {
        var slide = Stroke(beside(from), zoom: 1)
        session.touch(slide, ended: false)
        for along in stride(from: from + 8, through: to, by: 12) {
            slide.move(beside(along))
            session.touch(slide, ended: false)
        }
        return slide
    }
    session.buildings(.place(model))
    session.touch(sweep(20, length / 2), ended: true)
    await session.waitForInput()
    let first = session.map!.lots.map(\.plot.x).sorted()
    session.undo()
    await session.waitForInput()
    session.buildings(.place(model))
    session.touch(sweep(20, length / 2), ended: true)
    let second = sweep(length / 2 + 30, length - 10)
    await session.waitForInput()
    session.touch(second, ended: true)
    await session.waitForInput()
    precondition(session.map!.lots.count > first.count)
    session.undo()
    await session.waitForInput()
    precondition(session.map!.lots.map(\.plot.x).sorted() == first, "One undo takes the second row only")
    session.undo()
    await session.waitForInput()
    precondition(session.map!.lots.count == before)
    // A second finger ends the row. What is up stays.
    session.buildings(.place(model))
    await slide(false)
    precondition(session.map!.lots.count == before + up && session.row == nil)
    // A tap still puts up one.
    session.undo()
    await session.waitForInput()
    session.buildings(.place(model))
    session.touch(Stroke(beside(length / 2), zoom: 1), ended: true)
    await session.waitForInput()
    precondition(session.map!.lots.count == before + 1 && session.rowBuilt == nil)
}
