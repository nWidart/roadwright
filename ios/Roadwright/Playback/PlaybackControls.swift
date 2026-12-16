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
            Button {
                session.cue(.pause)
                session.playing.toggle()
                if !session.playing { session.save() }
            } label: {
                Image(systemName: session.playing ? "pause.fill" : "play.fill")
                    .font(.subheadline.bold())
                    .frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel(session.playing ? "Pause" : "Play")

            Menu {
                // Even tapping the current speed resumes a paused town.
                ForEach(Playback.Speed.allCases, id: \.self) { speed in
                    Button {
                        if phase == .active {
                            session.cue(.choose)
                            session.play(at: speed)
                        }
                    } label: {
                        Label {
                            Text("\(speed.name) · \(speed.rawValue)×")
                        } icon: {
                            if speed == session.speed { Image(systemName: "checkmark") }
                        }
                    }
                }
            } label: {
                VStack(spacing: 0) {
                    Text(budget).bold().fontWidth(.condensed)
                    ViewThatFits(in: .horizontal) {
                        Text(status.clock).fixedSize()
                        Text(status.clock.replacingOccurrences(of: "Day ", with: "D"))
                            .fontWidth(.compressed).fixedSize()
                        Text(status.clock.suffix(5))
                    }
                    HStack(spacing: 2) {
                        Text("\(session.speed.rawValue)×")
                        Image(systemName: "chevron.up").imageScale(.small)
                    }.bold()
                }
                .font(.caption2)
                .frame(minWidth: 44, maxWidth: .infinity, minHeight: 44)
                .contentShape(Rectangle())
            }
            .accessibilityLabel("Playback speed")
            .accessibilityValue("\(session.speed.name), \(status.clock), \(budget)")
            .accessibilityHint("Choose a speed to play")
        }
    }
}
