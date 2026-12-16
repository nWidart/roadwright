import CoreGraphics
import Foundation

extension Check {
    @MainActor
    static func checkOverlays(store: TownStore, input: Data, output: String) async throws {
        // The web round trip checks each boundary and colour against the browser.
        var scales: [String: [[Double]]] = [:]
        for (name, layer) in [("congestion", MapLayer.congestion), ("traffic", .flow), ("usage", .usage),
            ("logistics", .logistics), ("access", .access), ("noise", .noise), ("air", .air),
            ("mood", .mood), ("demand", .demand), ("live", .live)] {
            let scale = layer.scale
            scales[name] = scale.bands.map { [Double($0.lower), Double($0.rgb)] }
            for (index, band) in scale.bands.enumerated() {
                precondition(scale.group(band.lower) == index)
                if index > 0 { precondition(scale.group(band.lower.nextDown) == index - 1) }
            }
        }
        try JSONEncoder().encode(scales).write(to: URL(fileURLWithPath: output + ".layers.json"))

        precondition(MapLayer.mood.scale.group(-1) == -1)
        precondition([-1, 0, 0.0001, 0.1].map(MapLayer.noise.scale.group) == [0, 1, 2, 3])
        let lots: [Float] = [1,1,0,0,10,10, 4,3,0,0,10,10, 210,12,0,1,10,10]
        let workers: [Int32] = [0,2,2,-1, 0,2,0,2, 1,2,0,0, 1,2,0,1]
        let reach = DemandSurvey(buildings: lots, workers: workers, live: false, size: 250, filter: nil)
        precondition(reach.counts == [3,0,1] && reach.markers.count == 2)
        precondition(reach.corridors.map(\.count) == [3,1])
        precondition(reach.corridors[0].members.count == 3 && reach.markers.allSatisfy { $0.band == 0 })
        var changed = workers
        changed[3] = 2
        precondition(reach.matches(changed, live: false) && !reach.matches(changed, live: true))
        changed[2] = 1
        precondition(!reach.matches(changed, live: false))
        precondition(MapLayer.usage.needsRefresh(from: 4, to: 5))
        precondition(!MapLayer.live.needsRefresh(from: 4, to: 5))
        precondition(MapLayer.live.needsRefresh(from: 9, to: 12))
        let now = DemandSurvey(buildings: lots, workers: workers, live: true, size: 0, filter: 2)
        precondition(now.counts == [1,1,1] && now.markers.count == 2)
        precondition(now.markers.allSatisfy { $0.count == 1 && $0.band == 2 })
        let graph = HistoryPlot([nil, 2, nil, 2])
        precondition(graph.lines.map(\.count) == [1,1])
        precondition(graph.lines.last?.last == CGPoint(x: 1, y: 0.5))
        precondition(HistoryPlot([nil]).lines.isEmpty)
        precondition(HistoryPlot([2,4]).lines == [[CGPoint(x: 0, y: 1), CGPoint(x: 1, y: 0)]])
        let town = try store.add(input)
        let session = Session(store: store)
        session.load(.resume)
        await session.waitForInput()
        precondition(session.overlay == nil)
        session.showLayer(.congestion)
        await session.waitForInput()
        let roads = session.overlay!
        precondition(roads.groups == [0, 0])
        precondition(roads.geometry.lines.first?.path == session.map!.roads.first?.path)
        precondition(roads.geometry.lines[0].width == session.map!.roads[0].width)
        let line = roads.geometry.lines[0]
        precondition(line.strokeWidth(zoom: 8) == line.width)
        precondition(line.strokeWidth(zoom: 0.1) == 25)
        // The middle of the first road stays green at both zoom limits.
        for zoom in [0.03, 8.0] {
            let context = CGContext(data: nil, width: 20, height: 20, bitsPerComponent: 8, bytesPerRow: 80,
                space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            context.translateBy(x: 10, y: 10)
            context.scaleBy(x: zoom, y: zoom)
            context.translateBy(x: -line.path.boundingBox.midX, y: -line.path.boundingBox.midY)
            roads.draw(in: context, zoom: zoom)
            let pixel = context.data!.assumingMemoryBound(to: UInt8.self).advanced(by: 10 * 80 + 10 * 4)
            precondition(pixel[0] == 0x8f && pixel[1] == 0xe0 && pixel[2] == 0x7a)
        }
        session.filterLayer(0)
        session.findNext(in: CGSize(width: 350, height: 600))
        await session.waitForInput()
        precondition(session.overlay?.selected == 0 && session.camera != town.camera)
        session.findNext(in: CGSize(width: 600, height: 220))
        await session.waitForInput()
        precondition(session.overlay?.selected == 1)
        session.findNext(in: CGSize(width: 600, height: 220))
        await session.waitForInput()
        precondition(session.overlay?.selected == 0)
        session.filterLayer(1)
        session.findNext(in: CGSize(width: 350, height: 600))
        await session.waitForInput()
        precondition(session.overlay?.selected == nil && session.overlay?.filter == 1)
        for layer in [MapLayer.noise, .air, .access, .mood, .logistics, .demand, .live] {
            session.showLayer(layer)
            await session.waitForInput()
            let map = session.overlay!
            precondition(map.layer == layer && map.filter == nil)
            if layer == .access { precondition(map.groups.count == session.map!.snapshot.buildings.count / 6) }
        }
        session.showLayer(.flow)
        session.showLayer(.usage)
        await session.waitForInput()
        let lanes = session.overlay!
        precondition(lanes.layer == .usage && lanes.groups == [0, 0, 0, 0])
        precondition(lanes.geometry.lines[0].path != lanes.geometry.lines[1].path)
        precondition(session.saved && !session.canUndo)

        session.street()
        for x in [130, 370] {
            session.touch(Stroke(CGPoint(x: x, y: 400), zoom: 1.05), ended: true)
        }
        await session.waitForInput()
        session.stopDrawing()
        let bridge = session.overlay!
        precondition(bridge.groups.count == 10 && bridge.geometry.lines.count == 10)
        session.undo()
        await session.waitForInput()
        precondition(session.overlay?.groups == lanes.groups)
        session.redo()
        await session.waitForInput()
        precondition(session.overlay?.groups == bridge.groups)

        let geometry = session.overlay!.geometry
        session.playing = true
        await session.play { deadline in
            let tick = session.status!.tick
            if tick >= 100 { session.playing = false }
            else if tick >= 50 && session.speed == .normal { session.play(at: .fastest) }
            return deadline + .milliseconds(125)
        }
        precondition(session.speed == .fastest && session.status!.tick == 100)
        let live = session.overlay!
        precondition(live.geometry === geometry)
        precondition(live.groups.contains(1) && session.saved)
        let saved = try store.resume()!
        precondition(live.groups == saved.game.trafficValues(layer: .usage).map(MapLayer.usage.scale.group))
        session.load(.new(.classic(.hamlet), name: "Empty"))
        await session.waitForInput()
        precondition(session.overlay?.groups == [] && session.overlay?.geometry.lines.isEmpty == true)
        session.load(.slot(town.id))
        await session.waitForInput()
        precondition(session.overlay?.groups == live.groups && session.overlay?.geometry !== geometry)
        session.showLayer(nil)
        session.save()
        await session.waitForInput()
        let reopened = try store.resume()!
        precondition(session.overlay == nil && session.error == nil && reopened.game.save() == saved.game.save())
    }
}
