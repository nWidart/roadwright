import SwiftUI

struct FeedbackSettings: View {
    @ObservedObject var feedback: GameFeedback
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                Text("Sound & haptics").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                Spacer()
                Button("Done") { dismiss() }
                    .font(.subheadline.bold()).padding(.horizontal, 16)
                    .frame(minHeight: 44).background(sun, in: Capsule())
            }
            ScrollView {
                VStack(spacing: 16) {
                    Toggle(isOn: $feedback.mix.muted) {
                        Label("Mute audio", systemImage: "speaker.slash.fill")
                    }
                    .padding(14).catalogueCard(false)
                    VStack(spacing: 10) {
                        volume("Master", $feedback.mix.master)
                        volume("Effects", $feedback.mix.effects)
                        volume("Ambience", $feedback.mix.environment)
                        volume("Music", $feedback.mix.music)
                        Divider()
                        HStack {
                            Text("Play music")
                            Spacer()
                            Picker("Play music", selection: $feedback.mix.frequency) {
                                ForEach(SoundMix.Frequency.allCases, id: \.self) { frequency in
                                    Text(frequency.rawValue.capitalized).tag(frequency)
                                }
                            }.labelsHidden().pickerStyle(.menu)
                        }
                    }
                    .padding(16).catalogueCard(false)
                    .disabled(feedback.mix.muted)
                    Toggle(isOn: $feedback.mix.haptics) {
                        Label("Haptic feedback", systemImage: "iphone.radiowaves.left.and.right")
                    }
                    .padding(14).catalogueCard(false)
                    Button {
                        feedback.play(.roadBuilt)
                    } label: {
                        Label("Try road feedback", systemImage: "road.lanes")
                            .font(.subheadline.bold()).frame(maxWidth: .infinity, minHeight: 48)
                            .background(sun, in: Capsule())
                    }
                    .disabled(!feedback.mix.haptics && feedback.mix.volume * feedback.mix.effects == 0)
                    Text("Silent mode silences game audio. Haptics work independently.")
                        .font(.footnote).foregroundStyle(ink.opacity(0.75))
                }
                .font(.subheadline.weight(.medium)).padding(.bottom, 18)
            }.scrollBounceBehavior(.basedOnSize)
        }
        .padding(.horizontal, 18).padding(.top, 16)
        .foregroundStyle(ink).tint(ink).buttonStyle(.plain)
        .presentationBackground(paper).presentationCornerRadius(28)
        .presentationDragIndicator(.visible)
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
