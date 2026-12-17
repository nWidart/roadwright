import SwiftUI

extension Status {
    var budgetLabel: String { freeBuild ? "Free build" : "$\(budget)" }
}

struct TownBalance: View {
    let status: Status
    let sandbox: Bool
    let editing: Bool

    private var budget: String { sandbox ? "Sandbox" : status.budgetLabel }

    var body: some View {
        HStack(spacing: 0) {
            if editing {
                Label("Editing", systemImage: "pause.fill").font(.caption.bold())
                    .padding(.leading, 14)
            }
            balance.padding(.horizontal, 12)
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .frame(minHeight: 48, maxHeight: .infinity)
        .background(paper, in: Capsule())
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

struct PlaybackControls: View {
    @ObservedObject var session: Session
    @Environment(\.scenePhase) private var phase

    var body: some View {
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
            Capsule()
                .fill(ink.opacity(0.06).shadow(.inner(color: ink.opacity(0.16), radius: 1.5, y: 1)))
                .frame(height: 32)
                .padding(.horizontal, 3)
        }
        .overlay {
            Rectangle().fill(ink.opacity(0.16)).frame(width: 1, height: 16).allowsHitTesting(false)
        }
        .background {
            PlaybackRise().fill(paper).frame(width: 224).padding(.bottom, -1)
        }
    }
}

// Curve back down to the toolbar on either side of the playback buttons.
private struct PlaybackRise: Shape {
    func path(in rect: CGRect) -> Path {
        let x = rect.midX
        var path = Path()
        path.move(to: CGPoint(x: rect.minX, y: rect.maxY))
        path.addCurve(to: CGPoint(x: x - 24, y: rect.minY),
                      control1: CGPoint(x: x - 52, y: rect.maxY),
                      control2: CGPoint(x: x - 60, y: rect.minY))
        path.addLine(to: CGPoint(x: x + 24, y: rect.minY))
        path.addCurve(to: CGPoint(x: rect.maxX, y: rect.maxY),
                      control1: CGPoint(x: x + 60, y: rect.minY),
                      control2: CGPoint(x: x + 52, y: rect.maxY))
        path.closeSubpath()
        return path
    }
}
