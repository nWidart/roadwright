import SwiftUI

extension Status {
    var budgetLabel: String { freeBuild ? "Free build" : "$\(budget)" }
}

struct PlaybackControls: View {
    @ObservedObject var session: Session
    let status: Status
    @Environment(\.scenePhase) private var phase
    @State private var choosingSpeed = false

    private var budget: String { session.sandbox ? "Sandbox" : status.budgetLabel }

    var body: some View {
        HStack(spacing: 0) {
            if session.drawing {
                Label("Editing", systemImage: "pause.fill").font(.caption.bold())
                    .padding(.horizontal, 12)
                balance.padding(.trailing, 12)
            } else {
                Button {
                    session.cue(.pause)
                    session.playing.toggle()
                    if !session.playing { session.save() }
                } label: {
                    Image(systemName: session.playing ? "pause.fill" : "play.fill")
                        .font(.subheadline.bold())
                        .frame(width: 34, height: 34).background(sun, in: Circle())
                        .frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .accessibilityLabel(session.playing ? "Pause" : "Play")
                speedMenu
            }
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .frame(minHeight: 44)
        .padding(2).background(paper, in: Capsule())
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
        .frame(width: 92)
    }

    private var speedMenu: some View {
        Button {
            choosingSpeed = true
        } label: {
            HStack(spacing: 3) {
                balance
                Divider().frame(height: 22)
                Text("\(session.speed.rawValue)×").font(.subheadline.bold())
                Image(systemName: "chevron.down").font(.caption2.bold())
            }
            .fixedSize(horizontal: true, vertical: false)
            .padding(.trailing, 10).frame(minHeight: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Playback speed")
        .accessibilityValue("\(session.speed.name), \(status.clock), \(budget)")
        .accessibilityHint("Choose a speed to play")
        .popover(isPresented: $choosingSpeed) {
            VStack(spacing: 2) {
                ForEach(Playback.Speed.allCases, id: \.self) { speed in
                    Button {
                        choosingSpeed = false
                        guard phase == .active else { return }
                        session.cue(.choose)
                        session.play(at: speed)
                    } label: {
                        HStack {
                            Text(speed.name)
                            Spacer()
                            Text("\(speed.rawValue)×").bold()
                        }
                        .padding(.horizontal, 14).frame(minWidth: 154, minHeight: 44)
                        .background(speed == session.speed ? sun : .clear, in: Capsule())
                        .contentShape(Rectangle())
                    }
                    .accessibilityAddTraits(speed == session.speed ? .isSelected : [])
                }
            }
            .fixedSize().padding(6).foregroundStyle(ink).buttonStyle(.plain)
            .presentationBackground(paper).presentationCompactAdaptation(.popover)
        }
    }
}
