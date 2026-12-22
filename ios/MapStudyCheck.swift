import CoreGraphics
import Foundation

// The layers of the map, without a screen.
extension Check {
    static func checkLinkNames() {
        // Names of links along a row of shops move apart. The last finds no room.
        let row = (0..<6).map { CGPoint(x: 100 + 20 * CGFloat($0), y: 300) as CGPoint? }
        precondition(LinkNames.places(row).map { $0?.y } == [300, 281, 338, 262, 357, nil])
        precondition(LinkNames.places([nil, row[0]]) == [nil, row[0]])
    }

    // In the largest town: seven kinds of links, the links of one building, the
    // field over the ground.
    @MainActor
    static func checkMapStudy(store: TownStore) async throws {
        let file = try Data(contentsOf: URL(fileURLWithPath: "app/src/towns/playtests/level-100.json"))
        let town = try store.add(file)
        _ = town.game.advance(steps: 600)
        try store.save(town)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        let study = session.mapStudy, map = session.map!
        let view = CGRect(x: map.lots[0].bounds.midX - 200, y: map.lots[0].bounds.midY - 400, width: 400, height: 800)
        func look(until done: () -> Bool) async throws {
            for _ in 0..<200 where !done() {
                study.look(session, view: view)
                try await Task.sleep(for: .milliseconds(20))
            }
            precondition(done())
        }
        try await look { study.hasField }
        precondition(study.field == nil)

        // Freight.
        session.showLayer(.logistics)
        await session.waitForInput()
        var freight = session.overlay!
        precondition(freight.layer.scale.bands.map(\.label) == freight.freight!.states.map(\.name))
        precondition(freight.layer.scale.bands.map(\.rgb) == freight.freight!.states.map { Int($0.colour) })
        precondition(freight.counts == freight.freight!.states.map { Int($0.count) })
        precondition(!freight.freight!.focused && freight.counts.reduce(0, +) == freight.groups.count)
        let trader = map.lots.first { lot in
            _ = town.game.inspect(request: .building(x: lot.plot.x, y: lot.plot.y))
            return town.game.freightLinks().links.contains { !$0.caption.isEmpty }
        }!.plot
        session.inspect(.building(x: trader.x, y: trader.y))
        await session.waitForInput()
        freight = session.overlay!
        precondition(freight.freight!.focused && freight.freight!.links.count <= 24, "The card picks the links at once")
        session.filterLayer(freight.groups[0])
        await session.waitForInput()
        session.findNext(in: CGSize(width: 350, height: 600))
        await session.waitForInput()
        precondition(session.overlay!.selected.map { session.overlay!.groups[$0] } == freight.groups[0])
        session.dismissInspection()
        await session.waitForInput()
        precondition(session.overlay!.freight!.focused == false)

        // Noise. One group alone shows its plots, and the field goes.
        session.showLayer(.noise)
        await session.waitForInput()
        try await look { study.field != nil }
        precondition(study.field!.mode == .noise && study.hint.hasPrefix("Purple") && session.overlay!.hasField)
        precondition(fieldCovers(ground: study.field!.ground, left: Float(view.minX), top: Float(view.minY),
                                 right: Float(view.maxX), bottom: Float(view.maxY)))
        session.filterLayer(1)
        await session.waitForInput()
        try await look { study.field == nil }
        session.showLayer(.air)
        await session.waitForInput()
        try await look { study.field?.mode == .air }
        precondition(study.hint.hasPrefix("Amber"))
        session.showLayer(nil)
        await session.waitForInput()
        try await look { study.field == nil }
    }
}
