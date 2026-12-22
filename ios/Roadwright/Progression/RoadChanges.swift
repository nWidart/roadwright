import SwiftUI

// What the last road edit did to the trips. A numbered town also says who it
// helped, and where the queues of the rush stood.
struct RoadChanges: View {
    // Where VoiceOver goes when a banner opens the overview here.
    enum Part { case comparison, title }

    let comparison: String
    let report: RoadReport?
    @Binding var expanded: Bool
    let heard: AccessibilityFocusState<Part?>.Binding
    let open: (QueuePeak) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if report == nil {
                title.accessibilityAddTraits(.isHeader).accessibilityFocused(heard, equals: .title)
            }
            if !comparison.isEmpty {
                Text(comparison).bold().accessibilityFocused(heard, equals: .comparison)
            }
            if let report {
                // A button of our own, because VoiceOver must find it.
                Button { withAnimation { expanded.toggle() } } label: {
                    HStack {
                        title
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.right").font(.subheadline.bold())
                            .rotationEffect(.degrees(expanded ? 90 : 0))
                    }
                    .frame(minHeight: 44).contentShape(Rectangle())
                }
                .accessibilityLabel("Road report").accessibilityValue(expanded ? "Expanded" : "Collapsed")
                .accessibilityFocused(heard, equals: .title)
                if expanded { details(report) }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14).padding(.vertical, 8).catalogueCard(false)
    }

    private var title: some View {
        Text("Road report").font(.headline).multilineTextAlignment(.leading)
    }

    private func details(_ report: RoadReport) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            if !report.counts.isEmpty { Text(report.counts) }
            if !report.users.isEmpty { Text(report.users) }
            ForEach(report.queues, id: \.label) { queue in
                Button { open(queue) } label: {
                    HStack(spacing: 10) {
                        Text(queue.label).bold().multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                        Image(systemName: queue.node == nil ? "scope" : "arrow.triangle.branch")
                            .accessibilityHidden(true)
                    }
                    .frame(minHeight: 44).contentShape(Rectangle())
                }
            }
            if !report.loads.isEmpty { Text(report.loads) }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 6)
    }
}
