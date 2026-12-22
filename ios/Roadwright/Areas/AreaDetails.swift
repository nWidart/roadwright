import SwiftUI

struct AreaDetails: View {
    @ObservedObject var planner: AreaPlanner
    let showTown: (Int) -> Void
    let remove: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var removing = false

    var body: some View {
        NavigationStack {
            Form {
                if planner.draft == nil, planner.selection?.parent ?? 0 == 0, let plan = planner.report.plan {
                    Section("Plan a second town") {
                        Text(plan)
                        if planner.report.focus != nil {
                            Button("Show blue ring") {
                                planner.showRing()
                                dismiss()
                            }
                            .accessibilityHint("Show the place on the map")
                        }
                    }
                }
                if let draft = planner.draft {
                    Section {
                        TextField("Name", text: Binding(
                            get: { planner.draft?.area.name ?? "" },
                            set: { planner.draft?.area.name = $0 }
                        ))
                        .accessibilityLabel("Name")
                        Picker("Speciality", selection: Binding(
                            get: { planner.draft?.area.market ?? .local },
                            set: { planner.draft?.area.market = $0 }
                        )) {
                            ForEach(Market.allCases, id: \.self) { market in
                                Text(market.title).tag(market)
                            }
                        }
                    } footer: {
                        Text(draft.area.market.supply + " Save on the map to apply your changes.")
                    }
                    totals(draft.area)
                    if planner.report.areas.contains(where: { $0.id == draft.area.id }) {
                        Button("Remove area", role: .destructive) { removing = true }
                            .confirmationDialog("Remove this area?", isPresented: $removing, titleVisibility: .visible) {
                                Button("Remove area", role: .destructive, action: remove)
                            } message: {
                                Text(draft.area.parent == 0
                                     ? "This removes the town, its market and all its districts. Roads, buildings and people stay."
                                     : "This removes the district and its market. Roads, buildings and people stay.")
                            }
                    }
                } else if let area = planner.selection {
                    if let idea = planner.report.region.first(where: { $0.id == area.id })?.idea,
                       let target = planner.report.areas.first(where: { $0.id == idea.target }) {
                        Section("Route to check") {
                            Text(idea.text)
                            Button("Show \(target.name)") { showTown(target.id) }
                        }
                    }
                    totals(area)
                    if let notes = planner.report.notes.first(where: { Int($0.id) == area.id }) { connections(notes) }
                    region
                }
            }
            .navigationTitle(planner.draft == nil ? planner.selection?.name ?? "Towns & districts" : "Name & market")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { dismiss() } }
            .monospacedDigit()
        }
        .lineLimit(nil).buttonStyle(.automatic)
        .tint(ink).preferredColorScheme(.light)
    }

    private var region: some View {
        Section {
            ForEach(planner.report.region) { row in
                if let town = planner.report.areas.first(where: { $0.id == row.id }) {
                    Button { showTown(row.id) } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(town.name).bold()
                            Text("\(row.residents) residents · " + town.market.title
                                + (town.market == .local ? "" : " · \(row.open) open"))
                            if row.industry > 0 {
                                Text("Industry jobs filled · \(row.filled) / \(row.industry)")
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .multilineTextAlignment(.leading)
                    }
                }
            }
        } header: {
            Text("Regional report")
        } footer: {
            Text("Select a town to see it on the map. Paint around another settlement to compare jobs and visits. Borders do not build homes or create jobs.")
        }
    }

    private func totals(_ area: MapArea) -> some View {
        let data = planner.report.totals(area)
        return Section {
            LabeledContent("Residents", value: String(data.residents))
            LabeledContent("Jobs filled", value: "\(data.jobs) / \(data.places)")
            LabeledContent("Shops", value: String(data.shops))
            if data.homes > 0 {
                Text("\(data.exposed) of \(data.homes) residential buildings face noise or air pollution from nearby businesses.")
                    .font(.footnote)
            }
            if planner.draft == nil {
                if area.market == .local { Text(area.market.title) }
                else { LabeledContent(area.market.title, value: "\(data.open) open") }
                Text(area.market.supply).font(.footnote)
            }
        } header: {
            Text(area.parent == 0 ? "Town" : "District")
        } footer: {
            Text("Buildings count where their centres fall. Districts set their own speciality. Gold dots mark open markets.")
        }
    }

    private func connections(_ notes: AreaNotes) -> some View {
        Section {
            if !notes.noBorders.isEmpty { Text(notes.noBorders) }
            ForEach(notes.borders.indices, id: \.self) { i in
                let border = notes.borders[i]
                VStack(alignment: .leading, spacing: 5) {
                    Text(border.name).bold()
                    ForEach(border.counts, id: \.label) { LabeledContent($0.label, value: $0.value) }
                }
                .accessibilityElement(children: .combine)
            }
            if !notes.busVisits.isEmpty { Text(notes.busVisits) }
        } header: {
            Text("Across the border")
        } footer: {
            Text(notes.note)
        }
    }
}
