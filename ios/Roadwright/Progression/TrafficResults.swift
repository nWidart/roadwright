import SwiftUI

struct TrafficResults: View {
    let town: TownProgress
    let guide: (NextStep) -> Void

    let queue: QueueAdvice?
    let review: (QueueAdvice, Bool) -> Void
    var roads: RoadReport?
    @Binding var roadsOpen: Bool
    let openQueue: (QueuePeak) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Commutes and deliveries").font(.headline).accessibilityAddTraits(.isHeader)
            if let ratio = town.commute {
                Label("\(multiple(ratio)) as long as on empty roads",
                      systemImage: ratio > town.slows ? "exclamationmark.triangle" : "car")
                if let average = town.driveTime {
                    LabeledContent("Completed trips", value: "\(Int(average.rounded())) s on average")
                }
                if town.mission == nil {
                    Text("Growth slows past \(multiple(town.slows)) and stops at \(multiple(town.stops)).")
                        .font(.footnote)
                }
            } else {
                Text("Waiting for commutes or deliveries.")
            }
            if town.mission == nil { Text(town.growth) }
            if let change = roads?.change ?? (town.comparison.isEmpty ? nil : town.comparison), !change.isEmpty {
                Divider()
                Text(change).bold()
            }
            if let roads {
                Divider()
                RoadChanges(report: roads, expanded: $roadsOpen, open: openQueue).id("roads")
            }
            if let queue {
                Divider()
                Text("Queue at \(queue.clock)").font(.headline).accessibilityAddTraits(.isHeader)
                Text(queue.evidence)
                Text(queue.idea)
                ViewThatFits(in: .horizontal) {
                    HStack { actions(queue) }
                    VStack { actions(queue) }
                }
            }
            if !town.delays.isEmpty {
                Divider()
                Text("Worst junctions").font(.headline).accessibilityAddTraits(.isHeader)
                ForEach(town.delays.indices, id: \.self) { index in
                    let delay = town.delays[index]
                    Button { guide(.locate(x: delay.x, y: delay.y)) } label: {
                        HStack(spacing: 12) {
                            rank(index + 1, delay.lost)
                            Text(delay.words)
                            Spacer()
                            Image(systemName: "scope")
                        }
                        .bold().frame(minHeight: 44).contentShape(Rectangle())
                    }
                    .accessibilityLabel("Junction \(index + 1), \(delay.words)")
                    .accessibilityHint("Show on the map")
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }

    @ViewBuilder private func actions(_ report: QueueAdvice) -> some View {
        Button { review(report, true) } label: {
            Text("Junction lanes").bold().padding(.horizontal, 12)
                .frame(minHeight: 44).background(sun, in: Capsule())
        }
        Button { review(report, false) } label: {
            Text("Lane delay").bold().padding(.horizontal, 12)
                .frame(minHeight: 44).background(ink.opacity(0.08), in: Capsule())
        }
    }

    private func multiple(_ number: Float) -> String {
        number.formatted(.number.precision(.fractionLength(1))) + "×"
    }

    // Ten cars held up for a full minute fill the web game's ring.
    private func rank(_ number: Int, _ lost: Float) -> some View {
        let share = min(1, CGFloat(lost) / 600)
        let colour = share < 0.5 ? Color.orange : share < 1 ? .red : .pink
        return ZStack {
            Circle().stroke(ink.opacity(0.12), lineWidth: 4)
            Circle().trim(from: 0, to: share).stroke(colour, lineWidth: 4).rotationEffect(.degrees(-90))
            Text("\(number)").font(.caption.bold())
        }
        .frame(width: 29, height: 29)
    }
}

struct ObjectiveCard: View {
    let objective: Objective
    let guide: (NextStep) -> Void

    private var action: String {
        switch objective.action {
        case .road: "Draw street"
        case .place: "Place building"
        case .access: "Check trip access"
        case .logistics: "Show Logistics"
        case .inspect: "Inspect building"
        case .resident: "Inspect resident"
        case .locate: "Show junction"
        case .run, .wait: "Run the clock"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Next step").font(.headline).accessibilityAddTraits(.isHeader)
            Text(objective.text)
            Button { guide(objective.action) } label: {
                HStack {
                    Text(action).bold()
                    Spacer()
                    Image(systemName: "arrow.right")
                }
                .padding(.horizontal, 14).frame(minHeight: 44).background(sun, in: Capsule())
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
    }
}
