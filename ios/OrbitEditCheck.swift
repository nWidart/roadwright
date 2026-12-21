import Foundation

@MainActor
func checkOrbitEditing(input: Data, directory: URL) async throws {
    let session = Session(store: TownStore(directory: directory))
    session.load(.restore(input))
    await session.waitForInput()
    precondition(session.map?.snapshot.orbit != nil, "A restored town must support 3D without special build settings")
    let center = CGPoint(x: 201, y: 437)
    var camera = OrbitCamera(camera: Camera(x: 250, y: 400, zoom: 1.05))
    let original = session.map!.snapshot.roads
    let west = CGPoint(x: 130, y: 400), east = CGPoint(x: 370, y: 400)
    func contact(_ point: CGPoint) -> OrbitEdit {
        OrbitEdit(session: session, camera: camera, center: center,
                  screen: camera.project(point, center: center))!
    }
    func tap(_ point: CGPoint) {
        let edit = contact(point)
        edit.update(camera.project(point, center: center), ended: true)
    }

    session.street()
    await session.waitForInput()
    precondition(session.orbitTool == .street && !session.playing)
    tap(west)
    await session.waitForInput()
    precondition(session.start == west)
    let drag = contact(west)
    drag.update(camera.project(east, center: center), ended: false)
    await session.waitForInput()
    precondition(session.preview?.allowed == true)
    drag.cancel()
    drag.update(camera.project(east, center: center), ended: true)
    await session.waitForInput()
    precondition(session.start == west && session.preview == nil && !session.canUndo)

    // Vertical two-finger motion pans while building. Even after a turn
    // and a pinch, releasing on the other bank must spend exactly $240.
    var pair = OrbitGesture(first: CGPoint(x: 151, y: 437), second: CGPoint(x: 251, y: 437),
                            camera: camera, allowsTilt: false)
    let pan = pair.update(first: CGPoint(x: 151, y: 481), second: CGPoint(x: 251, y: 481), center: center)
    precondition(pan.elevation == camera.elevation)
    precondition(abs(pan.project(CGPoint(x: 250, y: 400), center: center).y - 481) < 0.001)
    camera = pair.update(first: CGPoint(x: 201, y: 406), second: CGPoint(x: 201, y: 556), center: center)
    precondition(abs(camera.angle - 3 * .pi / 4) < 0.001)
    let finger = camera.project(east, center: center)
    let lens = camera.magnified(at: finger, center: center)
    let anchor = lens.project(east, center: .zero)
    precondition(hypot(anchor.x, anchor.y) < 0.001 && lens.camera.zoom == camera.camera.zoom * 1.8)
    let finish = contact(east)
    finish.update(finger, ended: false)
    await session.waitForInput()
    precondition(session.preview?.cost == 240 && session.preview?.fingerEnd == east)
    finish.update(finger, ended: true)
    await session.waitForInput()
    precondition(session.status?.budget == 2760 && session.start == east && session.options.continuing)
    let built = session.map!.snapshot.roads
    precondition(built != original)
    let interrupted = contact(east)
    session.undo()
    interrupted.update(finger, ended: true)
    await session.waitForInput()
    precondition(session.start == west && session.map!.snapshot.roads == original)
    session.redo()
    await session.waitForInput()
    precondition(session.start == east && session.map!.snapshot.roads == built)
    session.stopDrawing()
    await session.waitForInput()
    precondition(session.orbitTool == nil && session.start == nil)

    session.load(.allTools(name: "Orbit", freeBuild: true))
    await session.waitForInput()
    session.chooseLayout(Session.layouts[3])
    let site = CGPoint(x: 610, y: 200)
    tap(site)
    await session.waitForInput()
    session.rotateInterchange(by: -15)
    await session.waitForInput()
    precondition(session.layout.canBuild && session.layout.preview?.note == "345°")
    // Five points of finger drift must not rotate the interchange.
    let jitter = contact(site)
    var release = camera.project(site, center: center)
    release.y += 5
    jitter.update(release, ended: true)
    await session.waitForInput()
    precondition(session.layout.site?.degrees == 345)
    let shifted = contact(site)
    shifted.update(camera.project(CGPoint(x: 475, y: 150), center: center), ended: false)
    await session.waitForInput()
    precondition(!session.layout.canBuild)
    shifted.cancel()
    await session.waitForInput()
    precondition(session.layout.canBuild && session.layout.preview?.note == "345°")

    session.street(Session.roads.first { $0.name == "Motorway" }!)
    tap(CGPoint(x: 320, y: 680))
    await session.waitForInput()
    tap(CGPoint(x: 900, y: 680))
    await session.waitForInput()
    session.backRoad()
    session.street()
    await session.waitForInput()
    session.chooseRoadHeight(1)
    await session.waitForInput()
    let level = Double(session.map!.snapshot.orbit!.levelHeight)
    func raised(_ x: CGFloat) -> CGPoint {
        camera.project(CGPoint(x: x, y: 740), height: level, center: center)
    }
    for x: CGFloat in [520, 700] {
        let screen = raised(x)
        OrbitEdit(session: session, camera: camera, center: center, screen: screen)!.update(screen, ended: true)
        await session.waitForInput()
    }
    let beforeRamp = session.map!.snapshot.roads
    session.beginRamp(.exit)
    tap(CGPoint(x: 400, y: 680))
    await session.waitForInput()
    let end = raised(520)
    OrbitEdit(session: session, camera: camera, center: center, screen: end)!.update(end, ended: true)
    await session.waitForInput()
    precondition(session.ramp.canBuild && session.preview?.toLevel == 1, session.roadHint)
    let line = session.preview!.line
    let moved = contact(site)
    moved.update(camera.project(.zero, center: center), ended: false)
    await session.waitForInput()
    moved.cancel()
    await session.waitForInput()
    precondition(session.ramp.canBuild && session.preview?.line == line)
    session.buildRamp()
    await session.waitForInput()
    precondition(session.map!.snapshot.roads != beforeRamp)
}
