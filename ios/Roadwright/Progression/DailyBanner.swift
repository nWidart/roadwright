import SwiftUI

struct DailyBanner: View {
    @ObservedObject var session: Session
    let notice: DailyNotice
    let openReport: () -> Void

    var body: some View {
        let day = notice.report
        HStack(alignment: .top, spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                Button { session.daily = nil } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(day.title).bold()
                        Text(day.attendance)
                        Text(day.paid)
                    }
                    .padding(.vertical, 6)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .accessibilityHint("Dismiss day results")
                if let note = notice.note(at: session.map?.snapshot.revision) {
                    Button { if session.followDay(notice) { openReport() } } label: {
                        Label(note.text, systemImage: note.link == .roadReport ? "list.bullet.rectangle" : "scope")
                            .bold().frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .accessibilityHint(note.hint)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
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
            AccessibilityNotification.Announcement("\(day.title). \(day.attendance) \(day.paid)").post()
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
