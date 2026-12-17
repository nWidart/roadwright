import SwiftUI

struct LevelButton: View {
    @ObservedObject var session: Session
    let level: UInt32
    let open: () -> Void
    @AppStorage("showLevelHints") private var showHints = true
    @State private var progress: TownProgress?

    private var hint: String? {
        guard sample != nil, let progress, progress.level == level, let hint = progress.mapHint else { return nil }
        return !session.playing && progress.objective?.action == .run ? "Play · \(hint)" : hint
    }

    // Refresh on an edit and occasionally as trips finish. Later levels
    // show just the button and need no mission survey during playback.
    private var sample: UInt64? {
        guard showHints, level <= 2, session.visibleLevel == level, let status = session.status else { return nil }
        return session.playing ? status.tick / 60 : status.tick
    }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 6) {
                Image(systemName: "star.fill").font(.footnote.bold())
                    .frame(width: 32, height: 32)
                    .background(sun, in: Circle())
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 4) {
                        Text("Level \(level)").font(.subheadline.bold())
                        Image(systemName: "chevron.right").font(.caption2.bold())
                    }
                    if let hint {
                        Text(hint).font(.caption.weight(.medium)).lineLimit(2)
                            .multilineTextAlignment(.leading)
                    }
                }
            }
            .lineLimit(1).minimumScaleFactor(0.75)
            .padding(.leading, 7).padding(.trailing, 14)
            .padding(.vertical, 5).frame(minHeight: 48, maxHeight: .infinity)
            .background(paper, in: Capsule()).contentShape(Capsule())
        }
        .accessibilityHint("Show goals and rewards")
        .task(id: sample) {
            guard sample != nil, let map = session.map else { return }
            let progress = await session.townProgress()
            guard !Task.isCancelled, session.map === map, progress?.level == level else { return }
            self.progress = progress
        }
    }
}
