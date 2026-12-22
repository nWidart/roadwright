import SwiftUI

// The longest queue, what to try, and the two ways to look at it.
struct QueueCard: View {
    let queue: QueueAdvice
    let review: (QueueAdvice, Bool) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(queue.title).font(.headline).accessibilityAddTraits(.isHeader)
            Text(queue.detail)
            Text(queue.idea)
            ViewThatFits(in: .horizontal) {
                HStack { actions }
                VStack(alignment: .leading) { actions }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading).padding(14)
        .background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }

    @ViewBuilder private var actions: some View {
        Button { review(queue, true) } label: {
            Text("Junction lanes").bold().padding(.horizontal, 12)
                .frame(minHeight: 44).background(sun, in: Capsule())
        }
        Button { review(queue, false) } label: {
            Text("Lane delay").bold().padding(.horizontal, 12)
                .frame(minHeight: 44).background(ink.opacity(0.08), in: Capsule())
        }
    }
}

struct WorstJunctions: View {
    let delays: [JunctionDelay]
    let guide: (NextStep) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Worst junctions").font(.headline).accessibilityAddTraits(.isHeader)
            ForEach(delays.indices, id: \.self) { index in
                let delay = delays[index]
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
        .frame(maxWidth: .infinity, alignment: .leading).padding(14).catalogueCard(false)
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
