import SwiftUI

// The next step in a numbered town. The words and the order come from Rust.
struct GoalGuide: View {
    let items: [GuideItem]
    let street: GoalHelp.Street
    let run: (GuideStep) -> Void
    let sketch: () -> Void
    let hide: () -> Void

    // The web game rewords the first button while the sketch shows.
    private var joined: String? {
        guard case .shown = street else { return nil }
        for case .preview(_, let joined, _) in items { return joined }
        return nil
    }

    private var firstButtons: Int? {
        items.firstIndex { if case .buttons = $0 { true } else { false } }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(items.indices, id: \.self) { index in
                switch items[index] {
                case .heading(let text): Text(text).bold()
                case .text(let text): Text(text)
                case .stops(let stops): row(stops)
                case .buttons(let buttons): row(buttons, renamed: index == firstButtons ? joined : nil)
                case .preview(let label, _, let missing):
                    switch street {
                    case .offered: GuideButton(label: label, primary: false, action: sketch)
                    case .shown(let street): GuideButton(label: street.label, primary: false, action: hide)
                    case .missing: Text(missing)
                    }
                }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func row(_ actions: [GuideAction], renamed: String? = nil) -> some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) { buttons(actions, renamed: renamed).fixedSize(horizontal: true, vertical: false) }
            VStack(alignment: .leading, spacing: 8) { buttons(actions, renamed: renamed) }
        }
    }

    private func buttons(_ actions: [GuideAction], renamed: String?) -> some View {
        ForEach(actions.indices, id: \.self) { index in
            GuideButton(label: index == 0 ? renamed ?? actions[index].label : actions[index].label,
                        primary: actions[index].primary) { run(actions[index].step) }
        }
    }
}

struct GuideButton: View {
    let label: String
    let primary: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(label).bold().multilineTextAlignment(.leading)
                .padding(.horizontal, 14).padding(.vertical, 6)
                .frame(minHeight: 44)
                .background(primary ? sun : ink.opacity(0.07), in: RoundedRectangle(cornerRadius: 22))
                .contentShape(Rectangle())
        }
        .buttonStyle(CardPress())
    }
}

// The guide on the map, under the level button. Levels 1 to 3 have one.
struct MapGuide: View {
    @ObservedObject var session: Session
    @AppStorage("showLevelHints") private var showHints = true
    @State private var last: (card: GoalCard, map: MapPaths)?
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dynamicTypeSize) private var type

    // Small towns are quick to read. Follow the worker closely.
    private var sample: UInt64? {
        guard showHints, let status = session.status else { return nil }
        return session.playing ? status.tick / 30 : status.tick
    }

    var body: some View {
        GeometryReader { proxy in
            if showHints, let last, !last.card.guide.isEmpty {
                // On its side, the tool bar takes two rows with larger text.
                let bar: CGFloat = height == .compact ? (type > .large ? 140 : 72) : 200
                let room = max(120, proxy.size.height - bar)
                Group {
                    if session.goalHelp.folded {
                        fold
                    } else {
                        ViewThatFits(in: .vertical) {
                            guide(last.card, on: last.map, in: proxy.size)
                            ScrollView { guide(last.card, on: last.map, in: proxy.size) }
                        }
                        .frame(maxWidth: min(335, proxy.size.width - 10 - type.cameraRoom), maxHeight: room, alignment: .top)
                    }
                }
                .font(.footnote).foregroundStyle(ink)
                .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                .padding(.leading, 10).padding(.top, 6)
            }
        }
        .task(id: sample) {
            guard sample != nil, let map = session.map else { return }
            let town = await session.townProgress()
            guard !Task.isCancelled, session.map === map else { return }
            last = town?.card.map { ($0, map) }
        }
    }

    // The guide goes away as soon as a tool or an inspection opens, so its
    // steps must not end with the view.
    private func guide(_ card: GoalCard, on map: MapPaths, in size: CGSize) -> some View {
        HStack(alignment: .top, spacing: 0) {
            GoalGuide(items: card.shortGuide, street: session.goalHelp.street(on: session.map)) { step in
                Task { await session.follow(step, on: map, compactHeight: height == .compact) }
            } sketch: {
                Task { await session.sketchStreet(card.joined, on: map, in: size) }
            } hide: {
                session.hideStreet()
            }
            .padding(.vertical, 12)
            Button { session.foldGuide(true) } label: {
                Image(systemName: "chevron.up").bold().frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("Hide next step")
        }
        .padding(.leading, 12)
        .background(paper, in: RoundedRectangle(cornerRadius: 18))
        .shadow(color: ink.opacity(0.18), radius: 4, y: 2)
        .buttonStyle(.plain)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Next step")
    }

    private var fold: some View {
        Button { session.foldGuide(false) } label: {
            Label("Next step", systemImage: "chevron.down").bold()
                .padding(.horizontal, 14).frame(minHeight: 44)
                .background(paper, in: Capsule()).contentShape(Capsule())
                .shadow(color: ink.opacity(0.18), radius: 4, y: 2)
        }
        .buttonStyle(.plain)
        .accessibilityHint("Show what to do next")
    }
}

// Each tap is a new request, also when it asks for the same step again.
struct GuideRequest: Identifiable {
    let id = UUID()
    let map: MapPaths
    var step: GuideStep?
    var sketch = false
    var size = CGSize.zero
}

// The words of the sketch stay in reach while the player draws the street.
struct SketchBar: View {
    @ObservedObject var session: Session
    let street: SuggestedStreet
    @Environment(\.dynamicTypeSize) private var type

    var body: some View {
        Button { session.hideStreet() } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text(session.goalHelp.joined).font(.caption.bold())
                Text(street.label).font(.caption.weight(.medium))
            }
            .multilineTextAlignment(.leading).lineLimit(2)
            .padding(.horizontal, 14).padding(.vertical, 5)
            .frame(minHeight: 48)
            .background(paper, in: RoundedRectangle(cornerRadius: 24)).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .shadow(color: ink.opacity(0.20), radius: 4, y: 2)
        .padding(.leading, 10).padding(.trailing, type.cameraRoom).padding(.top, 6)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private extension DynamicTypeSize {
    // The camera buttons on the right grow with the largest text.
    var cameraRoom: CGFloat { isAccessibilitySize ? 98 : 76 }
}
