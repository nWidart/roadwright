import UIKit

// Labels on new roads, above the map and below the controls. Touches go to
// the map. VoiceOver finds here what the map draws: the worst junctions, the
// labels and the links of a picked building.
final class MapBubbles: UIView {
    // Puts a place in the middle of the map, for VoiceOver.
    var show: ((CGPoint) -> Void)?
    private var notes: [NoteBubble] = []
    private var ground = CGAffineTransform.identity
    private var lift = CGVector.zero
    private var spoken: [MapElement] = []

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        contentMode = .redraw
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) { (view: Self, _) in view.notes.forEach { $0.restyle() } }
    }

    required init?(coder: NSCoder) { nil }

    // `room` is the part of the map that no bar covers.
    func update(_ session: Session, ground: CGAffineTransform, zoom: CGFloat, lift: CGVector = .zero, room: CGRect) {
        self.ground = ground
        self.lift = lift
        place(notes(session, zoom: zoom), zoom: zoom, session: session, room: room)
        speak(session)
    }

    private func notes(_ session: Session, zoom: CGFloat) -> [RoadNote] {
        guard let all = session.mapStudy.notes, zoom >= CGFloat(all.leastZoom),
              !(all.hideWhileBuilding && session.drawing) else { return [] }
        return all.notes
    }

    private func place(_ said: [RoadNote], zoom: CGFloat, session: Session, room: CGRect) {
        while notes.count > said.count { notes.removeLast().removeFromSuperview() }
        while notes.count < said.count {
            notes.append(NoteBubble())
            addSubview(notes.last!)
        }
        guard !said.isEmpty else { return }
        let far = zoom < 0.5 ? Int(session.mapStudy.notes?.mostFarOut ?? 0) : nil
        for (bubble, note) in zip(notes, said) { bubble.show(note, width: bounds.width - 16) }
        let points = said.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)).applying(ground) }
        let boxes = zip(points, notes).map { NotePlaces.box(at: $0, size: $1.size) }
        let view = bounds.applying(ground.inverted())
        let plots = session.map?.lots.lazy.map(\.bounds).filter { view.intersects($0) } ?? []
        let shown = NotePlaces.shown(boxes, room: room, taken: [], most: far) { box in
            let place = box.applying(self.ground.inverted())
            return plots.contains { $0.intersects(place) }
        }
        for i in notes.indices {
            notes[i].isHidden = !shown[i]
            notes[i].frame = CGRect(origin: boxes[i].origin, size: CGSize(width: boxes[i].width, height: boxes[i].height + NoteBubble.tail))
        }
    }

    private var scale: CGFloat { hypot(ground.a, ground.b) }

    // MARK: VoiceOver

    private func speak(_ session: Session) {
        guard session.bar == .play, let show else {
            if !spoken.isEmpty { spoken = []; accessibilityElements = [] }
            return
        }
        let rings = session.mapStudy.rings
        let shown = notes.filter { !$0.isHidden }
        let links = LinkNames.spoken(session.overlay?.names ?? [])
        let keys = (links.isEmpty ? [] : ["links"]) + rings.map { "ring \($0.rank)" } + shown.map(\.words)
        if spoken.map(\.key) != keys {
            // Keep an element that stays, or VoiceOver loses its place.
            let old = Dictionary(spoken.map { ($0.key, $0) }, uniquingKeysWith: { a, _ in a })
            spoken = keys.map { old[$0] ?? MapElement(key: $0, in: self) }
            accessibilityElements = spoken
        }
        let first = links.isEmpty ? 0 : 1
        if !links.isEmpty {
            spoken[0].accessibilityLabel = "Freight of the selected building"
            spoken[0].accessibilityValue = links.joined(separator: ". ")
            spoken[0].accessibilityTraits = .staticText
            spoken[0].accessibilityFrameInContainerSpace = CGRect(x: bounds.midX - 60, y: bounds.midY - 120, width: 120, height: 56)
        }
        for (element, ring) in zip(spoken.dropFirst(first), rings) {
            let at = CGPoint(x: CGFloat(ring.x), y: CGFloat(ring.y))
            element.accessibilityLabel = "\(ring.rank). \(ring.name), \(ring.label)"
            element.accessibilityHint = "Shows it in the middle of the map"
            element.accessibilityTraits = .button
            let level = CGFloat(ring.level)
            let point = CGPoint(x: at.x + lift.dx * level, y: at.y + lift.dy * level).applying(ground)
            let half = max(22, LostTimeMark.radius(zoom: scale) * scale + 4)
            element.accessibilityFrameInContainerSpace = CGRect(origin: point, size: .zero).insetBy(dx: -half, dy: -half)
            element.act = { show(at) }
        }
        for (element, note) in zip(spoken.dropFirst(first + rings.count), shown) {
            element.accessibilityLabel = note.words
            element.accessibilityTraits = .staticText
            element.accessibilityFrameInContainerSpace = note.frame
            element.act = nil
        }
    }

}

private final class MapElement: UIAccessibilityElement {
    let key: String
    var act: (() -> Void)?

    init(key: String, in view: UIView) {
        self.key = key
        super.init(accessibilityContainer: view)
    }

    override func accessibilityActivate() -> Bool {
        act?()
        return act != nil
    }
}

private final class NoteBubble: UIView {
    static let tail: CGFloat = 6
    private let label = UILabel()
    private(set) var size = CGSize.zero
    private var width: CGFloat = 0
    var words: String { label.text ?? "" }

    init() {
        super.init(frame: .zero)
        isOpaque = false
        contentMode = .redraw
        label.numberOfLines = 0
        label.textAlignment = .center
        label.textColor = paint(0x2b3350)
        addSubview(label)
        restyle()
    }

    required init?(coder: NSCoder) { nil }

    func restyle() {
        label.font = UIFontMetrics(forTextStyle: .caption1).scaledFont(for: .systemFont(ofSize: 12, weight: .medium))
        width = 0
    }

    func show(_ note: RoadNote, width: CGFloat) {
        alpha = CGFloat(note.opacity)
        guard words != note.text || self.width != width else { return }
        self.width = width
        label.text = note.text
        let most = min(width, UIFontMetrics(forTextStyle: .caption1).scaledValue(for: 208)) - 18
        let fit = label.sizeThatFits(CGSize(width: most, height: .greatestFiniteMagnitude))
        size = CGSize(width: ceil(min(most, fit.width)) + 18, height: ceil(fit.height) + 8)
        label.frame = CGRect(x: 9, y: 4, width: size.width - 18, height: size.height - 8)
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        let ink = paint(0x2b3350)
        let box = CGRect(x: 0, y: 0, width: bounds.width, height: bounds.height - Self.tail)
        let tail = UIBezierPath()
        tail.move(to: CGPoint(x: box.midX - 5, y: box.maxY - 1))
        tail.addLine(to: CGPoint(x: box.midX, y: bounds.maxY))
        tail.addLine(to: CGPoint(x: box.midX + 5, y: box.maxY - 1))
        ink.setFill()
        tail.fill()
        let card = UIBezierPath(roundedRect: box.insetBy(dx: 0.75, dy: 0.75), cornerRadius: 8)
        paint(0xfffcf5).withAlphaComponent(0.92).setFill()
        card.fill()
        ink.setStroke()
        card.lineWidth = 1.5
        card.stroke()
    }
}

