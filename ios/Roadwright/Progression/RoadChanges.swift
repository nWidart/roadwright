import SwiftUI

// What the last road edit did to the trips. A numbered town also says who it
// helped, and where the queues of the rush stood.
struct RoadChanges: View {
    let comparison: String
    let report: RoadReport?
    @Binding var expanded: Bool
    let open: (QueuePeak) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if report == nil { title.accessibilityAddTraits(.isHeader) }
            if !comparison.isEmpty { Text(comparison).bold() }
            if let report { details(report) }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14).padding(.vertical, 8).catalogueCard(false)
    }

    private var title: some View {
        Text("Road report").font(.headline).multilineTextAlignment(.leading)
    }

    private func details(_ report: RoadReport) -> some View {
        DisclosureGroup(isExpanded: $expanded) {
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
        } label: {
            title.frame(minHeight: 44)
        }
    }
}
