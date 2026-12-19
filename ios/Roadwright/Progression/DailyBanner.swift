import SwiftUI

struct DailyBanner: View {
    @ObservedObject var session: Session
    let notice: DailyNotice

    var body: some View {
        let day = notice.result
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                Button { session.daily = nil } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Day \(day.day) · \(day.attendance)").bold()
                        Text(day.payment)
                        if !notice.extra.isEmpty { Text(notice.extra) }
                    }
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .accessibilityHint("Dismiss day results")
                if let worst = notice.worst, notice.revision == session.map?.snapshot.revision {
                    Button { session.locateWorst(notice) } label: {
                        Label("Worst junction · \(worst.words)", systemImage: "scope")
                            .bold().frame(minHeight: 44)
                    }
                    .accessibilityHint("Show on the map")
                }
            }
            Button { session.daily = nil } label: {
                Image(systemName: "xmark").bold().frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Dismiss day results")
        }
        .reportBanner()
        .onAppear {
            guard session.daily?.id == notice.id, !notice.announced else { return }
            session.daily?.announced = true
            AccessibilityNotification.Announcement(
                "Day \(day.day). \(day.attendance). \(day.payment). \(notice.extra)"
            ).post()
        }
        .task(id: session.playing) {
            guard session.playing else { return }
            let start = ContinuousClock.now
            try? await Task.sleep(for: notice.remaining)
            session.passDay(start.duration(to: .now), id: notice.id)
        }
    }
}

struct CommuteBanner: View {
    let sample: CommuteSample
    let details: () -> Void
    let dismiss: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            Button(action: details) {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Road edit · \(sample.count) repeat commuters").bold()
                        Text(sample.averages)
                    }
                    Spacer(minLength: 4)
                    Image(systemName: "chevron.right")
                }
                .frame(minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityHint("Show commute details in Town overview")
            Button(action: dismiss) {
                Image(systemName: "xmark").bold().frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Dismiss commute comparison")
        }
        .reportBanner()
    }
}

private extension View {
    func reportBanner() -> some View {
        font(.caption).multilineTextAlignment(.leading).buttonStyle(.plain)
            .padding(.leading, 14).padding(.vertical, 4)
            .background(paper, in: RoundedRectangle(cornerRadius: 18))
            .frame(maxWidth: 340).padding(.horizontal, 8)
            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }
}
