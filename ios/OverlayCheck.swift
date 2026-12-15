import CoreGraphics
import Foundation

extension Check {
    @MainActor
    static func checkOverlays(store: TownStore, input: Data, output: String) async throws {
        // The web round trip checks each boundary and colour against the browser.
        var scales: [String: [[Double]]] = [:]
        for (name, layer) in [("congestion", TrafficLayer.congestion), ("traffic", .flow), ("usage", .usage)] {
            let scale = layer.scale
            scales[name] = scale.bands.map { [Double($0.lower), Double($0.rgb)] }
            for (index, band) in scale.bands.enumerated() {
                precondition(scale.group(band.lower) == index)
                if index > 0 { precondition(scale.group(band.lower.nextDown) == index - 1) }
            }
        }
        try JSONEncoder().encode(scales).write(to: URL(fileURLWithPath: output + ".layers.json"))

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
        precondition(live.groups == saved.game.trafficValues(layer: .usage).map(TrafficLayer.usage.scale.group))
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
