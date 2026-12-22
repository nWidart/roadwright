import Foundation

@MainActor
func checkAreas(root: URL, input: Data) async throws {
    let store = TownStore(directory: root)
    _ = try store.add(input)
    let session = Session(store: store)
    session.load(.resume)
    await session.waitForInput()
    session.toggleMenu()
    let report = try await session.areaReport()
    precondition(report.region.isEmpty && report.areas.isEmpty && !report.plots.isEmpty)
    var town = AreaDraft(report: report, parent: 0)
    town.brush = .box
    town.begin(CGPoint(x: 51, y: 30))
    town.move(CGPoint(x: -99, y: -25))
    town.move(CGPoint(x: -1, y: 0))
    town.finish()
    precondition(town.area.cells.count == 8 && town.area.contains(CGPoint(x: -1, y: 0)))
    precondition(!town.area.contains(CGPoint(x: -26, y: 0)))
    let border = AreaBorder(town.area)
    precondition(border.fill.boundingBoxOfPath == CGRect(x: -25, y: 0, width: 100, height: 50))
    precondition(border.fill.contains(CGPoint(x: -12, y: 12)))
    let outline = border.edge.copy(strokingWithWidth: 2, lineCap: .round, lineJoin: .round, miterLimit: 1)
    precondition(!outline.contains(CGPoint(x: 25, y: 12)) && outline.contains(CGPoint(x: 75, y: 12)))
    let painted = town.area.cells
    town.begin(.zero)
    town.move(CGPoint(x: 15000, y: 15000))
    town.finish()
    precondition(town.warning != nil && town.area.cells == painted)
    town.area.name = "  Île  "
    town.area.market = .food
    let west = try await session.applyAreas(town.plan(in: report))
    precondition(session.saved && session.canUndo && session.map?.townPins.first?.name == "Île")
    var district = AreaDraft(report: west, parent: 1)
    district.begin(CGPoint(x: -300, y: 12))
    district.move(CGPoint(x: 300, y: 12))
    district.finish()
    precondition(district.area.cells == town.area.cells)
    district.undo()
    precondition(district.area.cells.isEmpty)
    district.brush = .box
    district.begin(.zero)
    district.finish()
    district.area.market = .tools
    let nested = try await session.applyAreas(district.plan(in: west))
    precondition(nested.region.map(\.id) == [1])
    precondition(nested.hit(.zero)?.id == 2 && session.map?.townPins.count == 1)
    var sibling = AreaDraft(report: nested, parent: 1)
    sibling.brush = .box
    sibling.begin(.zero)
    sibling.finish()
    precondition(sibling.area.cells.isEmpty && !sibling.canUndo)
    var edit = AreaDraft(report: nested, parent: 0, existing: nested.areas[0])
    edit.mode = .erase
    edit.begin(.zero)
    edit.finish()
    precondition(edit.area.cells.count == 1 && edit.area.contains(.zero))
    edit.undo()
    edit.begin(.zero)
    edit.finish(cancelled: true)
    precondition(edit.area.cells.count == 8 && !edit.canUndo)
    var east = AreaDraft(report: nested, parent: 0)
    east.begin(.zero)
    east.finish()
    precondition(east.area.cells.isDisjoint(with: edit.area.cells))
    east.area.name = "île"
    do {
        _ = try await session.applyAreas(east.plan(in: nested))
        preconditionFailure("Accepted a duplicate name")
    } catch { precondition(error.localizedDescription.contains("already in use")) }
    do {
        _ = try await session.applyAreas(town.plan(in: report))
        preconditionFailure("Accepted an old plan")
    } catch { precondition(error.localizedDescription.contains("changed")) }
    let copy = try store.resume()!
    try copy.export().write(to: URL(fileURLWithPath: CommandLine.arguments[2] + ".areas.json"))
    let removed = try await session.applyAreas(edit.plan(in: nested, removing: true))
    precondition(removed.areas.isEmpty && session.map!.townPins.isEmpty)
    session.undo()
    await session.waitForInput()
    let restored = try await session.areaReport()
    precondition(restored.areas == nested.areas && session.map?.townPins.count == 1)
    precondition(session.status?.tick == 0 && session.camera == copy.camera)
    session.redo()
    await session.waitForInput()
    precondition(session.map!.townPins.isEmpty && session.saved)
    for bounds in [CGRect(x: 0, y: 0, width: 320, height: 568), CGRect(x: 0, y: 0, width: 640, height: 320)] {
        let p = CGPoint(x: 10, y: 100)
        var labels = AreaLabels(bounds: bounds, dots: [p])
        let first = labels.place(at: p, width: 140)!
        let second = labels.place(at: p, width: 120)!
        precondition(bounds.contains(first) && !second.intersects(first) && !first.contains(p))
        precondition(labels.place(at: p, width: 130) == nil)
    }
    try checkMarketReport()
}

// Name both banks of a grown town. Its workers and shoppers cross the border.
@MainActor
func checkAreaNotes(root: URL, input: String) async throws {
    let session = Session(store: TownStore(directory: root))
    session.load(.restore(try grownTown("day-12", beside: input)))
    await session.waitForInput()
    session.playing = false
    session.toggleMenu()
    let bare = try await session.areaReport()
    // The plan of a second town starts from a workplace that the ring marks.
    precondition(bare.plan?.contains("Food market") == true && bare.notes.isEmpty)
    precondition(bare.plots.contains { $0.pos == bare.focus && $0.kind == "shop" && $0.taken > 0 })
    precondition(bare.marks(painting: false).map(\.at) == [bare.focus!] && bare.marks(painting: true).isEmpty)
    let areas = [("West", -22, -9), ("East", -6, 18)].enumerated().map { index, area in
        var town = MapArea(id: index + 1, parent: 0, name: area.0)
        for x in area.1..<area.2 { for y in -8..<9 { town.cells.insert(AreaCell(x, y)) } }
        return town
    }
    _ = try await session.applyAreas(AreaEdit(report: bare, areas: areas))
    session.toggleMenu()
    let end = session.status!.tick + 3000
    session.play(at: .fastest)
    await session.play { deadline in
        if session.status!.tick >= end { session.playing = false }
        return deadline
    }
    await session.waitForInput()
    let report = try await session.areaReport()
    precondition(report.marks(painting: false).isEmpty && report.notes.map(\.id) == [1, 2])
    let west = report.notes[0].borders.first { $0.name == "East" }!, east = report.notes[1].borders.first { $0.name == "West" }!
    precondition(west.counts.map(\.label) == ["Jobs", "Arrivals", "Visits"] && report.notes[0].busVisits.contains("bus"))
    for (here, there) in zip(west.counts, east.counts) {
        // Who goes in on one side goes out on the other.
        let ways = here.value.components(separatedBy: " · ").map { Int($0.prefix { $0.isNumber })! }
        precondition(there.value == "\(ways[1]) in · \(ways[0]) out")
    }
    precondition(west.counts[1].value != "0 in · 0 out")
    precondition(Market.allCases.map(\.title) == ["Local shops", "Food market", "Craft market", "Tool market"])
    precondition(Market.food.supply.contains("recent food delivery"))
}

private func checkMarketReport() throws {
    let data = """
    {"region":[], "areas":[
      {"id":1,"name":"West","parent":0,"market":1,"cells":[[0,0],[1,0]]},
      {"id":2,"name":"Port","parent":1,"market":2,"cells":[[0,0]]},
      {"id":3,"name":"East","parent":0,"market":3,"cells":[[2,0]]}],
     "plots":[
      {"pos":[5,1],"kind":"home","taken":4,"places":6,"noise":1,"air":0,"open":false},
      {"pos":[6,2],"kind":"shop","taken":2,"places":3,"noise":0,"air":0,"open":true},
      {"pos":[25,0],"kind":"shop","taken":1,"places":4,"noise":0,"air":0,"open":true}],
     "commutes":[[[0,0],[25,0]],[[50,0],[0,0]],[[1,1],[2,2]]],
     "visits":[[[0,0],[50,0]],[[-1,0],[0,0]]]}
    """
    let report = try JSONDecoder().decode(AreaReport.self, from: Data(data.utf8))
    let town = report.totals(report.areas[0])
    precondition(town.residents == 4 && town.exposed == 1 && town.homes == 1)
    precondition(town.jobs == 3 && town.places == 7 && town.shops == 2 && town.open == 1)
    precondition(report.totals(report.areas[1]).open == 1)
    precondition(report.focus == nil && report.plan == nil)
}
