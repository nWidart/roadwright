import SwiftUI

struct LevelButton: View {
    @ObservedObject var session: Session
    let level: UInt32
    let open: () -> Void
    @AppStorage("showLevelHints") private var showHints = true
    @State private var hint: String?

    // Refresh on an edit and occasionally as trips finish. Later levels
    // show just the button and need no mission survey during playback.
    private var sample: UInt64? {
        guard showHints, level <= 2, let status = session.status else { return nil }
        return session.playing ? status.tick / 60 : status.tick
    }

    var body: some View {
        Button {
            session.playing = false
            open()
        } label: {
            HStack(spacing: 8) {
                HStack(spacing: 5) {
                    Image(systemName: "star.fill").imageScale(.small)
                    Text("Level \(level)")
                }
                .font(.subheadline.bold()).fixedSize()
                .padding(.horizontal, 10).frame(minHeight: 34)
                .background(sun, in: Capsule())
                if let hint, sample != nil {
                    Text(hint).font(.footnote.weight(.semibold))
                        .multilineTextAlignment(.leading).lineLimit(2)
                }
                Image(systemName: "chevron.right").font(.caption.bold()).padding(.trailing, 8)
            }
            .padding(4).background(paper, in: Capsule())
            .shadow(color: ink.opacity(0.20), radius: 4, y: 2)
            .frame(minHeight: 44).contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .accessibilityHint("Pause and show goals and rewards")
        .padding(.horizontal, 12).padding(.top, 6)
        .task(id: sample) {
            guard sample != nil, let map = session.map else { return }
            let progress = await session.townProgress()
            guard !Task.isCancelled, session.map === map, progress?.level == level else { return }
            hint = progress?.mapHint
        }
    }
}
