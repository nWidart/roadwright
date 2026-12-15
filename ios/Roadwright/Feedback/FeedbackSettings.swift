import SwiftUI

struct FeedbackSettings: View {
    @ObservedObject var feedback: GameFeedback

    var body: some View {
        VStack(spacing: 0) {
            Toggle(isOn: $feedback.mix.muted) {
                Label("Mute audio", systemImage: "speaker.slash.fill")
            }
            .frame(minHeight: 52)
            Divider()
            NavigationLink {
                VolumeSettings(feedback: feedback)
            } label: {
                HStack {
                    Label("Volume & music", systemImage: "slider.horizontal.3")
                    Spacer()
                    Text(feedback.mix.master.formatted(.percent.precision(.fractionLength(0))))
                        .foregroundStyle(ink.opacity(0.7))
                    Image(systemName: "chevron.right").font(.caption.bold())
                }
                .frame(minHeight: 52).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            Divider()
            Toggle(isOn: $feedback.mix.haptics) {
                Label("Haptic feedback", systemImage: "iphone.radiowaves.left.and.right")
            }
            .frame(minHeight: 52)
        }
        .padding(.horizontal, 16).padding(.vertical, 4)
        .catalogueCard(false)
        Text("Silent mode silences game audio. Haptics work independently.")
            .font(.footnote).foregroundStyle(ink.opacity(0.75))
        Button { feedback.play(.roadBuilt) } label: {
            Label("Try road feedback", systemImage: "road.lanes").capsuleAction()
        }
        .buttonStyle(CardPress())
        .disabled(!feedback.mix.canPreview)
        .opacity(feedback.mix.canPreview ? 1 : 0.45)
    }
}

private struct VolumeSettings: View {
    @ObservedObject var feedback: GameFeedback

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if feedback.mix.muted {
                    Label("Audio is muted. You can still adjust the levels.", systemImage: "speaker.slash")
                }
                VStack(spacing: 12) {
                    volume("Master", $feedback.mix.master)
                    volume("Effects", $feedback.mix.effects)
                    volume("Ambience", $feedback.mix.environment)
                    volume("Music", $feedback.mix.music)
                }
                .padding(16).catalogueCard(false)
                HStack {
                    Label("Play music", systemImage: "music.note")
                    Spacer()
                    Picker("Play music", selection: $feedback.mix.frequency) {
                        ForEach(SoundMix.Frequency.allCases, id: \.self) { frequency in
                            Text(frequency.rawValue.capitalized).tag(frequency)
                        }
                    }.labelsHidden().pickerStyle(.menu)
                }
                .padding(12).catalogueCard(false)
            }
            .font(.subheadline.weight(.medium))
            .frame(maxWidth: 560)
            .padding(18)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(paper)
        .navigationTitle("Volume & music")
    }

    private func volume(_ name: String, _ amount: Binding<Float>) -> some View {
        VStack(spacing: 0) {
            HStack {
                Text(name)
                Spacer()
                Text(amount.wrappedValue.formatted(.percent.precision(.fractionLength(0)))).monospacedDigit()
            }
            Slider(value: amount, in: 0...1, step: 0.05) { Text(name) }
        }
    }
}
