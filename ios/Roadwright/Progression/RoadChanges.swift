import SwiftUI

// The road report of a numbered town: who the last edit helped, and where
// the queues of the rush stood.
struct RoadChanges: View {
    let report: RoadReport
    @Binding var expanded: Bool
    let open: (QueuePeak) -> Void

    var body: some View {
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
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
        } label: {
            Text("Road changes and queues").font(.headline).multilineTextAlignment(.leading).frame(minHeight: 44)
        }
    }
}
