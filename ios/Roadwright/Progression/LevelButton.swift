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
        Button(action: open) {
            HStack(spacing: 6) {
                Image(systemName: "star.fill").font(.footnote.bold())
                    .frame(width: TopBarBadge.height, height: TopBarBadge.height)
                    .background(sun, in: Circle())
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 4) {
                        Text("Level \(level)").font(.subheadline.bold())
                        Image(systemName: "chevron.right").font(.caption2.bold())
                    }
                    if let hint, sample != nil {
                        Text(hint).font(.caption.weight(.medium)).lineLimit(2)
                            .multilineTextAlignment(.leading)
                    }
                }
            }
            .lineLimit(1).minimumScaleFactor(0.75)
            .padding(.leading, TopBarBadge.inset).padding(.trailing, 14)
            .padding(.vertical, 5).frame(minHeight: 48, maxHeight: .infinity)
            .background(paper, in: Capsule()).contentShape(Capsule())
        }
        .accessibilityHint("Show goals and rewards")
        .task(id: sample) {
            guard sample != nil, let map = session.map else { return }
            let progress = await session.townProgress()
            guard !Task.isCancelled, session.map === map, progress?.level == level else { return }
            hint = progress?.mapHint
        }
    }
}
