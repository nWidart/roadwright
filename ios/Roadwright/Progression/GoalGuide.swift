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
            VStack(spacing: 8) { buttons(actions, renamed: renamed) }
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
    @State private var card: GoalCard?
    @State private var step: GuideRequest?
    @Environment(\.verticalSizeClass) private var height

    // Small towns are quick to read. Follow the worker closely.
    private var sample: UInt64? {
        guard showHints, let status = session.status else { return nil }
        return session.playing ? status.tick / 30 : status.tick
    }

    var body: some View {
        GeometryReader { proxy in
            if showHints, let card, !card.guide.isEmpty {
                let room = max(120, proxy.size.height - (height == .compact ? 72 : 200))
                Group {
                    if session.goalHelp.folded {
                        fold(proxy)
                    } else {
                        ViewThatFits(in: .vertical) {
                            guide(card, in: proxy.size)
                            ScrollView { guide(card, in: proxy.size) }
                        }
                        .frame(maxWidth: min(335, proxy.size.width - 86), maxHeight: room, alignment: .top)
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
            card = town?.card
        }
        .task(id: step?.id) {
            guard let request = step else { return }
            if request.sketch {
                _ = await session.sketchStreet(card?.joined ?? "", on: request.map, in: request.size)
            } else if let step = request.step {
                _ = await session.follow(step, on: request.map, compactHeight: height == .compact)
            }
        }
    }

    private func guide(_ card: GoalCard, in size: CGSize) -> some View {
        HStack(alignment: .top, spacing: 0) {
            GoalGuide(items: card.shortGuide, street: session.goalHelp.street(on: session.map)) { action in
                if let map = session.map { step = GuideRequest(map: map, step: action) }
            } sketch: {
                if let map = session.map { step = GuideRequest(map: map, sketch: true, size: size) }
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

    private func fold(_ proxy: GeometryProxy) -> some View {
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

    var body: some View {
        Button { session.hideStreet() } label: {
            VStack(alignment: .leading, spacing: 1) {
                Text(session.goalHelp.joined).font(.caption.bold())
                Text(street.label).font(.caption.weight(.medium))
            }
            .multilineTextAlignment(.leading).lineLimit(2)
            .padding(.horizontal, 14).padding(.vertical, 5)
            .frame(minHeight: 48, maxHeight: .infinity)
            .background(paper, in: RoundedRectangle(cornerRadius: 24)).contentShape(Rectangle())
        }
    }
}
