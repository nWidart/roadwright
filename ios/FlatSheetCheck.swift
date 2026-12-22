import CoreGraphics
import Foundation
import QuartzCore

// A town with nothing but a few squares. A tile looks different when it shows
// others, and painting fails while memory is short.
private final class Squares: FlatPicture, @unchecked Sendable {
    let squares: [CGRect]
    private let lock = NSLock()
    private var short = false, tries = 0
    init(_ squares: [CGRect] = []) { self.squares = squares }

    var fails: Bool {
        get { lock.withLock { short } }
        set { lock.withLock { short = newValue } }
    }
    var painted: Int { lock.withLock { tries } }

    func signature(_ area: CGRect) -> Int { squares.filter { $0.intersects(area) }.map(\.minX).hashValue }

    func paint(_ tile: FlatGrid.Tile, of grid: FlatGrid) -> CGImage? {
        lock.withLock { tries += 1 }
        guard !fails else { return nil }
        let ctx = CGContext(data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue)!
        return ctx.makeImage()
    }
}

// A phone or a tablet, with its threads and its clock held by hand.
@MainActor
private final class Phone {
    var jobs: [(work: @Sendable () -> Void, then: FlatSheets.Then)] = []
    var timers: [(at: Double, then: FlatSheets.Then)] = []
    var now = 0.0
    private(set) var sheets: FlatSheets!
    private(set) var view = CGRect.zero
    private(set) var grid = FlatGrid(zoom: 1, scale: 3)

    private let root = CALayer(), size: CGSize, scale: CGFloat

    // Every layer below the map.
    var layers: [CALayer] {
        func below(_ layer: CALayer) -> [CALayer] { (layer.sublayers ?? []).flatMap { [$0] + below($0) } }
        return below(root)
    }

    init(_ size: CGSize = CGSize(width: 402, height: 874), scale: CGFloat = 3) {
        self.size = size
        self.scale = scale
        sheets = FlatSheets(root: root, work: { [unowned self] in jobs.append(($0, $1)) },
                            later: { [unowned self] in timers.append((now + $0, $1)) })
    }

    func look(at x: CGFloat, _ y: CGFloat = 0, zoom: CGFloat) {
        grid = FlatGrid(zoom: zoom, scale: scale * zoom)
        view = CGRect(x: x - size.width / 2 / zoom, y: y - size.height / 2 / zoom, width: size.width / zoom, height: size.height / zoom)
        sheets.move(to: view, zoom: zoom, screenScale: scale)
    }

    func paint() {
        for _ in 0..<40 where !jobs.isEmpty {
            let job = jobs.removeFirst()
            job.work()
            job.then()
        }
    }

    func wait(_ seconds: Double) {
        now += seconds
        let due = timers.filter { $0.at <= now }
        timers.removeAll { $0.at <= now }
        for timer in due { timer.then() }
        paint()
    }

    func ring(_ margin: Int = 1) -> Set<FlatGrid.Tile> { Set(grid.tiles(covering: view, margin: margin)) }
}

@MainActor
func checkSheets() {
    checkFollowing()
    checkZoom()
    checkStill()
    checkSmallerTown()
    checkLateBatches()
    checkShortMemory()
    checkMemoryWarning()
    checkTablet()
    checkCovered()
}

// The camera moves on every step while it follows a vehicle, so it never
// rests. The ground is sharp all the same, and what is behind goes.
@MainActor
private func checkFollowing() {
    let phone = Phone()
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 1)
    phone.wait(0.1)
    precondition(phone.sheets.sharpness == 3 && phone.sheets.held.detail == phone.ring())
    var most = 0
    for metre in 1...1000 {
        phone.look(at: CGFloat(metre), zoom: 1.5)
        phone.wait(0.05)
        most = max(most, phone.sheets.held.detail.count)
        if metre == 10 { precondition(phone.sheets.sharpness == 4.5, "The ground stays soft while the camera follows") }
    }
    let held = phone.sheets.held.detail
    precondition(most <= 54 && held.isSubset(of: phone.ring()), "\(most) tiles kept on the way, \(held.count) at the end")
    precondition(held.isSuperset(of: phone.ring(0)))
}

// A pinch stretches what is there. Once it rests, one sharp sheet is left.
@MainActor
private func checkZoom() {
    let phone = Phone()
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    phone.wait(0.1)
    for step in 1...10 {
        phone.look(at: 0, zoom: 2 + 0.1 * CGFloat(step))
        phone.wait(0.016)
        precondition(phone.sheets.sharpness == 6, "The pinch painted before it rested")
    }
    let old = Set(FlatGrid(zoom: 2, scale: 6).tiles(covering: phone.view))
    phone.now += 0.1
    phone.timers.removeLast().then()
    // The new sheet is on its way. Of the old one only what shows is left.
    precondition(phone.jobs.count == 1 && phone.sheets.sharpness == 6)
    precondition(phone.sheets.held.detail == old, "\(phone.sheets.held.detail.count) old tiles beside the new ones, for \(old.count)")
    phone.paint()
    precondition(phone.sheets.sharpness == 9 && phone.sheets.held.detail == phone.ring() && phone.sheets.held.previous.isEmpty)
}

// A plain layer fades for a moment when it changes, and then the old streets
// show beside the new ones while the camera moves. On a Mac nothing fades, so
// ask each layer: it has to answer that it does nothing.
@MainActor
private func checkStill() {
    let phone = Phone()
    phone.sheets.cover((FlatGrid(zoom: 0.3, scale: 1), CGRect(x: 0, y: 0, width: 2000, height: 500)))
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    phone.wait(0.1)
    precondition(phone.layers.count > 2)
    for layer in phone.layers {
        for change in ["sublayers", "contents", "position", "transform", kCAOnOrderIn, kCAOnOrderOut] {
            precondition(layer.action(forKey: change) is NSNull, "The ground fades when its \(change) change")
        }
    }
}

// The base covers the town. It must not keep what is outside a smaller one.
@MainActor
private func checkSmallerTown() {
    let phone = Phone(), grid = FlatGrid(zoom: 0.3, scale: 1)
    let large = CGRect(x: 0, y: 0, width: 2000, height: 500), small = CGRect(x: 0, y: 0, width: 900, height: 500)
    phone.sheets.cover((grid, large))
    phone.sheets.show(Squares([CGRect(x: 1900, y: 100, width: 20, height: 20)]))
    phone.look(at: 0, zoom: 2)
    phone.wait(0.1)
    precondition(phone.sheets.held.base == Set(grid.tiles(covering: large)))
    phone.sheets.cover((grid, small))
    phone.sheets.show(Squares())
    phone.paint()
    precondition(phone.sheets.held.base == Set(grid.tiles(covering: small)), "The base keeps a road that went")
}

@MainActor
private func checkLateBatches() {
    let phone = Phone()
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    // One that comes back after the camera went elsewhere leaves nothing behind.
    phone.look(at: 5000, zoom: 2)
    phone.paint()
    phone.wait(0.1)
    precondition(phone.sheets.held.detail == phone.ring())
    // Another town: a batch of the last one is not shown.
    phone.sheets.show(Squares([phone.view]))
    let late = phone.jobs
    phone.jobs = []
    precondition(!late.isEmpty)
    phone.sheets.reset()
    for job in late { job.work(); job.then() }
    precondition(phone.sheets.held.detail.isEmpty && phone.jobs.isEmpty)
    // An edit while painting: the tiles are compared again.
    phone.sheets.show(Squares())
    phone.sheets.show(Squares([phone.view]))
    phone.paint()
    let last = Squares([phone.view])
    phone.sheets.show(last)
    phone.paint()
    precondition(last.painted == 0, "An edit that shows nothing here painted again")
}

// A tile that failed keeps its old picture, and gets another try later.
@MainActor
private func checkShortMemory() {
    let phone = Phone()
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    phone.wait(0.1)
    let tile = phone.grid.tiles(covering: phone.view)[0]
    let town = Squares([phone.view])
    town.fails = true
    let count = phone.ring(0).count
    let before = phone.sheets.contents(tile) as! CGImage
    phone.sheets.show(town)
    phone.paint()
    precondition(town.painted <= count, "\(town.painted) tries at once for \(count) tiles")
    precondition(phone.sheets.contents(tile) as! CGImage === before)
    town.fails = false
    phone.wait(1)
    precondition(phone.sheets.contents(tile) as! CGImage !== before, "A tile that failed counts as painted")
    // The same with nothing there yet.
    let empty = Phone()
    let short = Squares()
    short.fails = true
    empty.sheets.show(short)
    empty.look(at: 0, zoom: 2)
    empty.paint()
    precondition(short.painted <= count, "\(short.painted) tries at once for an empty map")
    short.fails = false
    empty.wait(1)
    empty.wait(1)
    precondition(empty.sheets.held.detail == empty.ring())
}

// After a memory warning the map gets whole and sharp again by itself, with
// no move of the camera.
@MainActor
private func checkMemoryWarning() {
    let (rest, edit, move, zoom) = (Phone(), Phone(), Phone(), Phone())
    let town = Squares([CGRect(x: -20, y: -20, width: 40, height: 40)])
    for phone in [rest, edit, move, zoom] {
        phone.sheets.show(Squares())
        phone.look(at: 0, zoom: 2)
        phone.wait(0.1)
    }
    rest.sheets.dropSpare()
    precondition(rest.sheets.held.detail == rest.ring(0))
    // While the tiles are compared after an edit.
    edit.sheets.show(town)
    edit.sheets.dropSpare()
    // While the camera is on its way elsewhere.
    move.look(at: 150, zoom: 2)
    move.sheets.dropSpare()
    // While a sharper sheet is on its way.
    zoom.look(at: 0, zoom: 4)
    zoom.sheets.dropSpare()
    for (name, phone) in [("rest", rest), ("an edit", edit), ("a move", move), ("a zoom", zoom)] {
        phone.wait(1)
        phone.wait(1)
        precondition(phone.sheets.sharpness == phone.grid.scale && phone.sheets.held.previous.isEmpty)
        precondition(phone.sheets.held.detail == phone.ring(), "After a warning at \(name) \(phone.sheets.held.detail.count) of \(phone.ring().count) tiles are back")
    }
    precondition(town.painted > 0)
    checkRest()
}

// After a warning the squares just out of view stay away for a moment,
// whatever the camera does, and the view stays sharp. That moment gets longer
// if the memory is short again each time they are back.
@MainActor
private func checkRest() {
    let phone = Phone()
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    phone.paint()
    // The ring is on its way.
    phone.timers.removeLast().then()
    precondition(phone.jobs.count == 1 && phone.sheets.held.detail == phone.ring(0))
    var metre = 0
    // How long the ring stays away, in tenths of a second.
    func away() -> Int {
        phone.paint()
        for tenth in 0...600 {
            let held = phone.sheets.held.detail
            if held == phone.ring() { return tenth }
            precondition(held == phone.ring(0), "\(held.count) tiles after \(tenth) tenths, for \(phone.ring(0).count) in view")
            metre += 5
            phone.look(at: CGFloat(metre), zoom: 2)
            phone.paint()
            phone.wait(0.1)
        }
        fatalError("What is just out of view never comes back")
    }
    for wait in [20, 40, 80, 160, 320, 320] {
        phone.sheets.dropSpare()
        let found = away()
        precondition(abs(found - wait) <= 1, "The ring is back after \(found) tenths, not \(wait)")
    }
    // Warnings that come together are one.
    phone.wait(61)
    phone.sheets.dropSpare()
    phone.wait(1)
    phone.sheets.dropSpare()
    precondition(abs(away() - 20) <= 1)
}

// The largest iPad, either way up: sharp at every zoom, and a camera that
// moves on paints each tile once.
@MainActor
private func checkTablet() {
    for size in [CGSize(width: 1032, height: 1376), CGSize(width: 1376, height: 1032)] {
        let tablet = Phone(size, scale: 2)
        tablet.sheets.show(Squares())
        for zoom in [0.03, 0.1, 0.31, 0.7, 1, 1.9, 3.3, 5, 8] as [CGFloat] {
            tablet.look(at: 0, zoom: zoom)
            tablet.wait(0.1)
            precondition(tablet.sheets.sharpness == 2 * zoom && tablet.sheets.held.detail == tablet.ring(), "The map is soft at zoom \(zoom)")
        }
        let town = Squares()
        tablet.look(at: 0, zoom: 2)
        tablet.wait(0.1)
        tablet.sheets.show(town)
        tablet.paint()
        var seen = tablet.ring()
        let before = seen.count
        for step in 1...600 {
            tablet.look(at: CGFloat(step), CGFloat(step) / 3, zoom: 2)
            // A batch takes a few frames.
            if step % 4 == 0 { tablet.paint() }
            precondition(tablet.sheets.held.detail.isSuperset(of: tablet.ring(0)), "A gap at step \(step)")
            seen.formUnion(tablet.ring())
        }
        precondition(town.painted <= seen.count - before, "\(town.painted) tiles painted for \(seen.count - before) new ones")
    }
}

// A map under another full screen needs no pictures until it shows again.
@MainActor
private func checkCovered() {
    let phone = Phone()
    phone.sheets.cover((FlatGrid(zoom: 0.3, scale: 1), CGRect(x: 0, y: 0, width: 900, height: 500)))
    phone.sheets.show(Squares())
    phone.look(at: 0, zoom: 2)
    phone.wait(0.1)
    phone.sheets.awake = false
    phone.look(at: 10, zoom: 2)
    phone.sheets.show(Squares())
    phone.wait(0.1)
    precondition(phone.sheets.held.detail.isEmpty && phone.sheets.held.base.isEmpty, "A covered map keeps its pictures")
    phone.sheets.awake = true
    phone.wait(0.1)
    precondition(phone.sheets.held.detail == phone.ring() && !phone.sheets.held.base.isEmpty)
}
