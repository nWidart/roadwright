import CoreGraphics
import Foundation

struct LandTile: Hashable {
    let x: Int32
    let y: Int32

    // A letter for the column and a number for the row, as on a paper map.
    func name(radius: Int32) -> String {
        let column = UnicodeScalar(65 + Int(x + radius))!
        return "\(column)\(y + radius + 1)"
    }

    // The name on the card of a scouted tile, as Rust writes it.
    var coordinates: String { "(\(x), \(y))" }

    static func tiles(_ coordinates: [Int32]) -> Set<Self> {
        Set(stride(from: 0, to: coordinates.count, by: 2).map {
            Self(x: coordinates[$0], y: coordinates[$0 + 1])
        })
    }
}

extension MapPaths {
    var tileTokens: Int { Int(snapshot.tiles[5]) }
    var landSummary: String {
        if snapshot.unlockable.isEmpty { return "All tiles open" }
        return tileTokens == 1 ? "1 token" : "\(tileTokens) tokens"
    }
}

extension LandScout {
    var tile: LandTile { LandTile(x: x, y: y) }
}

extension LandSite {
    var point: CGPoint { CGPoint(x: CGFloat(x), y: CGFloat(y)) }
}

enum LandAction {
    case buy, advance, exchange(LandSwap)

    // An exchange is an edit like a road. The other two are for good.
    var undoable: Bool { if case .exchange = self { true } else { false } }
}

// Scouting the land around a town on a numbered map: the card of a tile, what
// the player does with it, and the site that shows on the map. Rust writes the
// words. Any other town buys its tiles with `Session.unlockTile`.
struct LandScouting {
    // Whether tiles in this town can be scouted. Nil until the sheet has asked.
    var scouts: Bool?
    var scout: LandScout?
    // A site that an earlier purchase opened, for a building that is still in
    // the deck.
    var guide: LandSite?
    // Why Rust refused the last action, or empty.
    var refusal = ""
    // An action is under way, until the town is saved.
    var busy = false
    // The sheet is open, so its card has to keep up with the town.
    var showing = false

    // The tile that the last action opened.
    struct Opened: Equatable {
        let id = UUID()
        let tile: LandTile
        let swapped: Bool
        let revision: UInt32?
    }
    var last: Opened?

    // A site on the map, until the roads or the land change.
    struct Mark {
        let site: LandSite
        let revision: UInt32?
        let marks: [MapMark]
        // Where the map went to show the site. It fits the site again as its
        // card changes, until the player moves the map.
        var view: Camera?

        init(_ site: LandSite, revision: UInt32?) {
            self.site = site
            self.revision = revision
            marks = [MapMark(label: site.label, at: site.point)]
        }
    }
    var mark: Mark?
    // Where the card of that site is on the screen.
    var card: CGRect?
}

extension Session {
    private var landRevision: UInt32? { map?.snapshot.revision }

    // Undo takes an exchange back while it is the last edit.
    var openedLand: LandScouting.Opened? { land.last.flatMap { $0.revision == landRevision ? $0 : nil } }

    var landSite: LandSite? { land.mark.flatMap { $0.revision == landRevision && !loading ? $0.site : nil } }

    // The sheet opened. The card of a tile stays when the player comes back
    // from a site on the map. Without one, show what the town needs first: a
    // way to a site for a building that has none, or the site it got.
    func openLand() {
        land.showing = true
        if land.mark == nil { land.scout = nil }
        land.mark = nil
        queueLand { [self] in
            if land.scouts == nil { land.scouts = await numberedTown() }
            if land.scouts == true && land.scout == nil { await readLand(nil) }
        }
    }

    func closeLand() {
        land.showing = false
        land.refusal = ""
    }

    // Scout a tile next to the town. The tile of the open card closes it.
    func scoutLand(_ tile: LandTile) {
        guard !land.busy else { return }
        land.refusal = ""
        land.last = nil
        if land.scout?.tile == tile {
            land.scout = nil
            return
        }
        cue(.choose)
        queueLand { [self] in await readLand(tile) }
    }

    // Do one thing with the scouted tile of `card`, the card that was on
    // screen, so that a late tap never acts on another tile. A refusal shows on
    // a fresh card and not as an alert.
    func changeLand(_ action: LandAction, on card: LandScout) {
        guard !land.busy, land.scout?.tile == card.tile, !loading, !drawing else { return }
        land.busy = true
        land.refusal = ""
        land.last = nil
        queueLand { [self] in
            defer { land.busy = false }
            // Another tile was on its way, or another town, which has no card.
            guard land.scout?.tile == card.tile, !loading, !drawing else { return }
            let reason = await commitLand(action, on: card)
            guard reason.isEmpty else {
                land.refusal = reason
                cue(.refused)
                await readLand(card.tile)
                return
            }
            try await finishLand(undoable: action.undoable) {
                land.last = .init(tile: card.tile, swapped: action.undoable, revision: landRevision)
                land.scout = nil
                switch action {
                // A purchase that Rust warned about may leave a building
                // without a site, so ask for the way out.
                case .buy: if card.warning != nil { await readLand(nil) }
                case .advance, .exchange: if let relief = card.relief { locate(relief.site) }
                }
            }
        }
    }

    // Undo the exchange that `openedLand` tells of, but no older edit: a second
    // tap may come before the town without the exchange shows.
    func undoExchange() {
        guard let exchange = openedLand, exchange.swapped, !land.busy, canUndo else { return }
        land.busy = true
        undo { [self] in openedLand == exchange }
        queueLand { [self] in
            defer { land.busy = false }
            // The town may need the way out again that the exchange gave.
            if openedLand != exchange && land.showing && land.scout == nil { await readLand(nil) }
        }
    }

    // Show a site a little above the middle, so that the card under it leaves
    // its name in sight.
    func locate(_ site: LandSite) {
        if bar == .menu { toggleMenu() }
        dismissInspection()
        land.mark = .init(site, revision: landRevision)
        focus(site.point, above: 60)
        land.mark?.view = camera
        showSite(beside: land.card)
        saveCamera()
    }

    func hideSite() { land.mark = nil }

    // The card of the site is at `card`, or went away. Fit the site in the room
    // that the card and the bars leave.
    func showSite(beside card: CGRect?) {
        land.card = card
        guard let card, let site = landSite, let camera, land.mark?.view == camera else { return }
        let next = camera.showing(site, beside: card, center: CGPoint(x: mapSize.width / 2, y: mapSize.height / 2),
                                  basis: overlayBasis)
        land.mark?.view = next
        guard next != camera else { return }
        self.camera = next
        saveCamera()
    }

    // Read the card of a tile, or with no tile the one that the town needs
    // first. Call it in the queue.
    private func readLand(_ tile: LandTile?) async {
        let (guide, card) = await surveyLand(tile)
        land.guide = guide
        land.scout = card
    }

    // A new map or level shows. The card belongs to the town it was read from.
    func followLand() {
        if land.mark != nil && landSite == nil { land.mark = nil }
        // An action reads the land again itself.
        guard let card = land.scout, !land.busy,
              card.revision != landRevision || card.level != status?.level else { return }
        guard land.showing else { land.scout = nil; return }
        queueLand { [self] in
            guard land.scout?.tile == card.tile else { return }
            await readLand(card.tile)
        }
    }
}

extension Camera {
    // The camera that shows a site with its street, and its name below. `basis`
    // turns the ground as the screen shows it.
    func showing(_ site: LandSite, beside card: CGRect, center: CGPoint, basis: CGAffineTransform) -> Camera {
        // The name has a fixed size on the screen: two lines of its largest text.
        let name = CGSize(width: 230, height: 64)
        let room = Self.room(above: card, center: center)
        let at = site.point.applying(basis)
        let ground = stride(from: 0, to: site.street.count, by: 2).reduce(CGRect(origin: at, size: .zero).insetBy(dx: -10, dy: -10)) {
            $0.union(CGRect(origin: site.street.point($1).applying(basis), size: .zero))
        }
        let zoom = min(zoom, room.width / ground.width, max(20, room.height - name.height) / ground.height)
        // Both in points now, from the site.
        let whole = CGRect(x: (ground.minX - at.x) * zoom, y: (ground.minY - at.y) * zoom,
                           width: ground.width * zoom, height: ground.height * zoom)
            .union(CGRect(x: -name.width / 2, y: 0, width: name.width, height: 10 * zoom + name.height))
        let middle = CGPoint(x: at.x + (whole.midX - room.midX + center.x) / zoom,
                             y: at.y + (whole.midY - room.midY + center.y) / zoom).applying(basis.inverted())
        return Camera(x: middle.x, y: middle.y, zoom: zoom)
    }
}
