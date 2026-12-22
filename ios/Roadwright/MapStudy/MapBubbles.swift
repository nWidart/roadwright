import UIKit

// Labels on new roads and the reading under a finger, above the map and below
// the controls. Touches go to the map. VoiceOver finds here what the map
// draws: the reading in the middle, the worst junctions, the labels and marks.
final class MapBubbles: UIView {
    // How the map that owns this moves for VoiceOver.
    struct Moves {
        // What is in the middle of the map, as for a finger that rests there.
        var middle: () -> (CGPoint, CGFloat)?
        var show: (CGPoint) -> Void
        var pan: (CGPoint) -> Void
    }

    var moves: Moves?
    private weak var session: Session?
    private var notes: [NoteBubble] = []
    private let card = ReadingCard()
    // The outline of what the finger reads, with a white line in a dark one.
    private let outer = CAShapeLayer(), inner = CAShapeLayer()
    private var ground = CGAffineTransform.identity
    private var lift = CGVector.zero
    private var spoken: [MapElement] = []
    private var marks: [MapMark] = []

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        isOpaque = false
        for line in [outer, inner] {
            line.fillColor = nil
            line.lineJoin = .round
            line.lineCap = .round
            line.actions = ["path": NSNull(), "lineWidth": NSNull(), "strokeColor": NSNull()]
            layer.addSublayer(line)
        }
        // Like the bars, so the map stays in sight under the largest text.
        maximumContentSizeCategory = .extraExtraExtraLarge
        card.isHidden = true
        addSubview(card)
        registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) { (view: Self, _) in view.notes.forEach { $0.restyle() } }
    }

    required init?(coder: NSCoder) { nil }

    // The area planner has marks and no readings.
    func mark(_ marks: [MapMark], ground: CGAffineTransform) {
        self.marks = marks
        self.ground = ground
    }

    func update(_ session: Session, ground: CGAffineTransform, zoom: CGFloat, lift: CGVector = .zero) {
        self.session = session
        let study = session.mapStudy
        self.ground = ground
        self.lift = lift
        let safe = bounds.inset(by: safeAreaInsets), onItsSide = traitCollection.verticalSizeClass == .compact
        let outline = study.reading.flatMap(outline)
        trace(outline, study.reading)
        var taken: [CGRect] = []
        if let reading = study.reading, let finger = study.hold.point {
            card.show(reading, width: bounds.width - 16)
            let (frame, overKey) = ReadingPlace.frame(card.size, finger: finger, target: outline?.boundingBoxOfPath, in: safe,
                                                      bar: session.barHeight, key: session.legendHeight, onItsSide: onItsSide)
            card.frame = frame
            study.cover(key: overKey)
            card.isHidden = false
            taken = [card.frame.union(CGRect(origin: finger, size: .zero).insetBy(dx: -12, dy: -12))]
        } else {
            card.isHidden = true
        }
        let room = ReadingPlace.room(in: safe, bar: session.barHeight, key: session.legendHeight, onItsSide: onItsSide)
        place(notes(session, zoom: zoom), zoom: zoom, session: session, room: room, taken: taken)
    }

    private func notes(_ session: Session, zoom: CGFloat) -> [RoadNote] {
        guard let all = session.mapStudy.notes, zoom >= CGFloat(all.leastZoom),
              !(all.hideWhileBuilding && session.drawing) else { return [] }
        return all.notes
    }

    private func place(_ said: [RoadNote], zoom: CGFloat, session: Session, room: CGRect, taken: [CGRect]) {
        while notes.count > said.count { notes.removeLast().removeFromSuperview() }
        while notes.count < said.count {
            notes.append(NoteBubble())
            insertSubview(notes.last!, belowSubview: card)
            notes.last!.restyle()
        }
        guard !said.isEmpty else { return }
        let far = zoom < 0.5 ? Int(session.mapStudy.notes?.mostFarOut ?? 0) : nil
        for (bubble, note) in zip(notes, said) { bubble.show(note, width: bounds.width - 16) }
        let points = said.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)).applying(ground) }
        let boxes = zip(points, notes).map { NotePlaces.box(at: $0, size: $1.size) }
        let view = bounds.applying(ground.inverted())
        let plots = session.map?.lots.lazy.map(\.bounds).filter { view.intersects($0) } ?? []
        let shown = NotePlaces.shown(boxes, room: room, taken: taken, most: far) { box in
            let place = box.applying(self.ground.inverted())
            return plots.contains { $0.intersects(place) }
        }
        for i in notes.indices {
            notes[i].isHidden = !shown[i]
            notes[i].frame = CGRect(origin: boxes[i].origin, size: CGSize(width: boxes[i].width, height: boxes[i].height + NoteBubble.tail))
        }
    }

    // The outline of what the finger points at, in points.
    private func outline(_ reading: MapReading) -> CGPath? {
        let count = reading.line.count / 2
        guard count > 0 else { return nil }
        let points = (0..<count).map { i -> CGPoint in
            let level = i < reading.levels.count ? CGFloat(reading.levels[i]) : 0
            let p = reading.line.point(2 * i)
            return CGPoint(x: p.x + lift.dx * level, y: p.y + lift.dy * level).applying(ground)
        }
        let path = CGMutablePath()
        if reading.kind == .junction {
            let r = max(9, CGFloat(reading.width) / 2 * scale)
            path.addEllipse(in: CGRect(origin: points[0], size: .zero).insetBy(dx: -r, dy: -r))
        } else {
            path.addLines(between: points)
            if reading.kind != .road { path.closeSubpath() }
        }
        return path
    }

    private var scale: CGFloat { hypot(ground.a, ground.b) }

    private func trace(_ path: CGPath?, _ reading: MapReading?) {
        outer.path = path
        inner.path = reading?.kind == .road ? nil : path
        guard let reading else { return }
        if reading.kind == .road {
            outer.strokeColor = paint(0x429aff).withAlphaComponent(0.32).cgColor
            outer.lineWidth = CGFloat(reading.width) * scale + 3
        } else {
            outer.strokeColor = paint(0x2b3350).cgColor
            outer.lineWidth = 4
            inner.strokeColor = UIColor.white.cgColor
            inner.lineWidth = 2
        }
    }

    // MARK: VoiceOver

    // Only what reads the screen asks for these, so a frame costs nothing.
    override var accessibilityElements: [Any]? {
        get { speak(); return spoken }
        set {}
    }

    private func speak() {
        // Keep an element that stays, or VoiceOver loses its place.
        let old = Dictionary(spoken.map { ($0.key, $0) }, uniquingKeysWith: { a, _ in a })
        spoken = []
        func add(_ key: String, _ label: String, _ traits: UIAccessibilityTraits, _ place: @escaping (MapBubbles) -> CGRect) -> MapElement {
            let element = old[key] ?? MapElement(key: key, in: self)
            element.accessibilityLabel = label
            element.accessibilityTraits = traits
            element.place = place
            spoken.append(element)
            return element
        }
        func square(_ at: CGPoint, _ half: CGFloat) -> CGRect { CGRect(origin: at, size: .zero).insetBy(dx: -half, dy: -half) }
        if let session, session.bar == .play, let moves {
            describe(add("map", "Map", .button) { square(CGPoint(x: $0.bounds.midX, y: $0.bounds.midY), 60) }, moves)
            let links = LinkNames.spoken(session.overlay?.names ?? [])
            if !links.isEmpty {
                add("links", "Freight of the selected building", .staticText) {
                    CGRect(x: $0.bounds.midX - 60, y: $0.bounds.midY - 120, width: 120, height: 56)
                }.accessibilityValue = links.joined(separator: ". ")
            }
            for ring in session.mapStudy.rings {
                let at = CGPoint(x: CGFloat(ring.x), y: CGFloat(ring.y)), level = CGFloat(ring.level)
                let element = add("ring \(ring.rank)", "\(ring.rank). \(ring.name), \(ring.label)", .button) { map in
                    let point = CGPoint(x: at.x + map.lift.dx * level, y: at.y + map.lift.dy * level).applying(map.ground)
                    return square(point, max(22, LostTimeMark.radius(zoom: map.scale) * map.scale + 4))
                }
                element.accessibilityHint = "Shows it in the middle of the map"
                element.act = { moves.show(at) }
            }
            for note in notes where !note.isHidden {
                _ = add(note.words, note.words, .staticText) { [weak note] _ in note?.frame ?? .zero }
            }
        }
        for mark in marks {
            _ = add(mark.label, mark.label, .image) { square(mark.at.applying($0.ground), 22) }
        }
    }

    private func describe(_ map: MapElement, _ moves: Moves) {
        guard map.act == nil else { return }
        map.accessibilityHint = "Reads what is in the middle"
        map.act = { [weak self] in self?.readMiddle() }
        let steps = [("Look left", 1.0, 0.0), ("Look right", -1, 0), ("Look up", 0, 1), ("Look down", 0, -1)]
        map.accessibilityCustomActions = steps.map { name, x, y in
            UIAccessibilityCustomAction(name: name) { [weak self] _ in
                guard let self else { return false }
                moves.pan(CGPoint(x: x * bounds.width / 3, y: y * bounds.height / 4))
                readMiddle()
                return true
            }
        }
    }

    private func readMiddle() {
        guard let session, let (point, zoom) = moves?.middle() else { return }
        let layer = session.overlay?.layer.reading ?? .none
        Task {
            let found = await session.study { MapStudy.read($0, at: point, zoom: zoom, layer: layer) }
            let words = found.flatMap { $0 }.map { [$0.title, $0.detail, $0.status].filter { !$0.isEmpty }.joined(separator: ". ") }
            UIAccessibility.post(notification: .announcement, argument: words ?? "Nothing here")
        }
    }
}

private final class MapElement: UIAccessibilityElement {
    let key: String
    var act: (() -> Void)?
    // The map moves under an element, so its place is worked out when asked.
    var place: (MapBubbles) -> CGRect = { _ in .zero }
    private weak var map: MapBubbles?

    init(key: String, in map: MapBubbles) {
        self.key = key
        self.map = map
        super.init(accessibilityContainer: map)
    }

    override var accessibilityFrame: CGRect {
        get { map.map { UIAccessibility.convertToScreenCoordinates(place($0), in: $0) } ?? .zero }
        set {}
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
        label.font = UIFontMetrics(forTextStyle: .caption1).scaledFont(for: .systemFont(ofSize: 12, weight: .medium),
                                                                             compatibleWith: traitCollection)
        width = 0
    }

    func show(_ note: RoadNote, width: CGFloat) {
        alpha = CGFloat(note.opacity)
        guard words != note.text || self.width != width else { return }
        self.width = width
        label.text = note.text
        let most = min(width, UIFontMetrics(forTextStyle: .caption1).scaledValue(for: 208, compatibleWith: traitCollection)) - 18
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

private final class ReadingCard: UIView {
    private var shown: (MapReading, CGFloat, UIContentSizeCategory)?
    private let title = UILabel(), detail = UILabel(), status = UILabel(), dot = UIView()
    private let row = UIStackView(), stack = UIStackView()
    private(set) var size = CGSize.zero

    init() {
        super.init(frame: .zero)
        backgroundColor = paint(0xfffcf5)
        layer.cornerRadius = 11
        layer.shadowColor = paint(0x2b3350).cgColor
        layer.shadowOffset = CGSize(width: 0, height: 3)
        layer.shadowOpacity = 0.5
        layer.shadowRadius = 3
        for label in [title, detail, status] {
            label.numberOfLines = 0
            label.textColor = paint(0x2b3350)
        }
        dot.layer.cornerRadius = 4
        dot.layer.borderWidth = 1.5
        dot.layer.borderColor = paint(0x2b3350).cgColor
        dot.widthAnchor.constraint(equalToConstant: 8).isActive = true
        dot.heightAnchor.constraint(equalToConstant: 8).isActive = true
        row.spacing = 6
        row.alignment = .center
        row.addArrangedSubview(dot)
        row.addArrangedSubview(status)
        stack.axis = .vertical
        stack.spacing = 2
        for view in [title, detail, row] { stack.addArrangedSubview(view) }
        addSubview(stack)
    }

    required init?(coder: NSCoder) { nil }

    func show(_ reading: MapReading, width: CGFloat) {
        let text = traitCollection.preferredContentSizeCategory
        if let shown, shown == (reading, width, text) { return }
        shown = (reading, width, text)
        for (label, style, size, weight) in [(title, UIFont.TextStyle.subheadline, 15.0, UIFont.Weight.bold),
                                             (detail, .footnote, 13, .regular), (status, .footnote, 13, .bold)] {
            label.font = UIFontMetrics(forTextStyle: style)
                .scaledFont(for: .systemFont(ofSize: size, weight: weight), compatibleWith: traitCollection)
        }
        title.text = reading.title
        detail.text = reading.detail
        detail.isHidden = reading.detail.isEmpty
        status.text = reading.status
        row.isHidden = reading.status.isEmpty
        dot.backgroundColor = switch reading.tone {
        case .good: paint(0x51cf66)
        case .warn: paint(0xffd94d)
        case .bad: paint(0xff665e)
        case .neutral: paint(0xa4d5ff)
        }
        let wide = UIFontMetrics(forTextStyle: .footnote).scaledValue(for: reading.kind == .stop ? 292 : 240,
                                                                         compatibleWith: traitCollection)
        let most = min(width, wide) - 20
        for label in [title, detail] { label.preferredMaxLayoutWidth = most }
        status.preferredMaxLayoutWidth = most - 14
        let fit = stack.systemLayoutSizeFitting(CGSize(width: most, height: 0), withHorizontalFittingPriority: .defaultLow,
                                               verticalFittingPriority: .fittingSizeLevel)
        size = CGSize(width: ceil(min(most, fit.width)) + 20, height: ceil(fit.height) + 15)
        stack.frame = CGRect(x: 10, y: 7, width: size.width - 20, height: size.height - 15)
    }
}
