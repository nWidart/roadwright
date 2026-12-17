import SwiftUI

extension Status {
    var budgetLabel: String { freeBuild ? "Free build" : "$\(budget)" }
}

struct PlaybackControls: View {
    @ObservedObject var session: Session
    let status: Status
    @Environment(\.scenePhase) private var phase

    private var budget: String { session.sandbox ? "Sandbox" : status.budgetLabel }

    var body: some View {
        HStack(spacing: 0) {
            if session.drawing {
                Label("Editing", systemImage: "pause.fill").font(.caption.bold())
                    .padding(.horizontal, 12)
            } else {
                playback
            }
            balance.padding(.trailing, 6)
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .frame(minHeight: 48, maxHeight: .infinity)
        .background(paper, in: Capsule())
    }

    private var playback: some View {
        HStack(spacing: 0) {
            Button {
                session.cue(.pause)
                session.playing.toggle()
                if !session.playing { session.save() }
            } label: {
                Image(systemName: session.playing ? "pause.fill" : "play.fill")
                    .padding(.leading, 5)
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel(session.playing ? "Pause" : "Play")

            Button {
                guard phase == .active else { return }
                session.cue(.choose)
                session.play(at: session.speed.next)
            } label: {
                Text("\(session.speed.rawValue)×")
                    .padding(.trailing, 5)
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("Playback speed")
            .accessibilityValue("\(session.speed.rawValue)×")
            .accessibilityHint("Play at \(session.speed.next.rawValue)×")
        }
        .font(.subheadline.bold())
        .background {
            Capsule().fill(sun)
                .frame(height: TopBarBadge.height)
                .padding(.horizontal, TopBarBadge.inset)
        }
        .overlay { Divider().frame(height: 18).allowsHitTesting(false) }
    }

    private var balance: some View {
        VStack(spacing: 0) {
            Text(budget).font(.subheadline.bold())
            ViewThatFits(in: .horizontal) {
                Text(status.clock).fixedSize()
                Text(status.clock.replacingOccurrences(of: "Day ", with: "D"))
                    .fontWidth(.compressed).fixedSize()
                Text(status.clock.suffix(5))
            }
            .font(.caption)
        }
        .frame(width: 84)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(budget), \(status.clock)")
    }
}
