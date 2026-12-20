import Foundation

@MainActor
func checkOrbitTools(input: Data, directory: URL) async throws {
    let session = Session(store: TownStore(directory: directory))
    session.load(.restore(input))
    await session.waitForInput()
    let center = CGPoint(x: 192, y: 390)
    var camera = OrbitCamera(camera: Camera(x: 130, y: 400, zoom: 2), angle: 1.15, elevation: 0.44)
    func contact(_ p: CGPoint) -> OrbitEdit {
        OrbitEdit(session: session, camera: camera, center: center, screen: p)!
    }
    func tap(_ point: CGPoint) async {
        let p = camera.project(point, center: center)
        contact(p).update(p, ended: true)
        await session.waitForInput()
    }
    let ground = JunctionPoint(node: 2, x: 130, y: 400, level: 0)
    let deck = JunctionPoint(node: 1, x: 130, y: 400, level: 2)
    let map = session.map!
    let height = 2 * Double(map.snapshot.orbit!.levelHeight)
    let input = OrbitRoadInput(camera: camera, center: center, map: map,
                               options: RoadOptions(assisted: false), paired: false)
    let raised = camera.project(CGPoint(x: 130, y: 400), height: height, center: center)
    precondition(JunctionSelection.nearest(input.begin(raised), in: [deck, ground]) == 1)
    precondition(JunctionSelection.nearest(input.begin(center), in: [ground, deck]) == 2)
    precondition(JunctionSelection.nearest(input.begin(CGPoint(x: 192, y: 414)), in: [ground]) == 2)
    precondition(JunctionSelection.nearest(input.begin(CGPoint(x: 192, y: 415)), in: [ground]) == nil)
    session.street()
    await tap(CGPoint(x: 130, y: 400))
    await tap(CGPoint(x: 370, y: 400))
    session.junctions()
    precondition(session.orbitTool == .junction)
    let first = contact(center)
    first.hold(at: center)
    await session.waitForInput()
    precondition(session.junction.hover != nil)
    first.cancel()
    first.update(center, ended: true)
    await session.waitForInput()
    precondition(session.junction.hover == nil && session.junction.panel == nil)
    await tap(CGPoint(x: 130, y: 400))
    precondition(session.junction.panel?.canLight == true)
    session.changeJunction(.lights(on: true))
    await session.waitForInput()
    precondition(session.junction.panel?.lit == true)
    session.stopDrawing()
    session.buses(.open)
    await session.waitForInput()
    precondition(session.orbitTool == .buses && !session.drawing)
    session.startLine()
    await session.waitForInput()
    let cancelled = contact(center)
    cancelled.cancel()
    cancelled.update(center, ended: true)
    await session.waitForInput()
    precondition(session.transit.draft!.stops.isEmpty)
    await tap(CGPoint(x: 130, y: 360))
    camera.angle += .pi
    await tap(CGPoint(x: 130, y: 460))
    precondition(session.transit.plan?.paths.count == 2)
    session.buses(.change(session.transit.draft!.service))
    await session.waitForInput()
    precondition(session.transit.stops.count == 2 && !session.drawing)
    let stop = session.transit.stops[0]
    var p = camera.project(stop.pos, center: center)
    p.y += 17
    session.touch(OrbitRoadInput(camera: camera, center: center, map: map,
                                 options: RoadOptions(assisted: false), paired: false).begin(p), ended: true)
    await session.waitForInput()
    precondition(session.transit.page == .stop(stop.id))
    session.stopDrawing()
}
