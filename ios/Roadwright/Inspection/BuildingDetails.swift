import SwiftUI

struct BuildingDetails: View {
    @ObservedObject var session: Session
    let building: BuildingReport

    var body: some View {
        HStack {
            Image("lot-\(building.model)").resizable().scaledToFit().frame(width: 40, height: 40)
            VStack(alignment: .leading) {
                Text(building.occupancy).bold()
                if building.shoppers > 0 {
                    Text("\(building.shopping) of \(building.shoppers) here now")
                } else {
                    Text("\(building.shopping) here now")
                }
            }
            Spacer()
            Button("Move") { session.moveInspectedBuilding() }
                .fontWeight(.bold).frame(minWidth: 44, minHeight: 44)
                .accessibilityLabel("Move this building")
        }
        let score = building.satisfaction.formatted(.percent.precision(.fractionLength(0)))
        Text("Satisfaction · \(score)\(building.provisional ? " · Provisional" : "")").bold()
        if building.needs.contains(where: { $0.state == "pending" }) {
            Text("No measured drive to work yet.")
        } else if !building.hasTrip {
            Text("No completed trip yet.")
        }
        Picker("Building details", selection: $session.inspector.people) {
            Text("Needs").tag(false)
            Text(building.residents ? "Residents" : "Workers").tag(true)
        }.pickerStyle(.segmented)
        if session.inspector.people { residentsAndWorkers } else { needs }
    }

    @ViewBuilder private var needs: some View {
        if let supplied = building.supplied {
            Text("\(supplied.count) of \(building.takes.count) products supplied").bold()
            ForEach(building.takes, id: \.self) { product in
                Label(product, systemImage: supplied.contains(product) ? "checkmark.circle" : "clock")
            }
        } else if !building.takes.isEmpty {
            Text("Takes " + building.takes.joined(separator: " or ").lowercased())
        }
        if let makes = building.makes { Text("Makes " + makes.lowercased()) }
        if let stock = building.stock { Text(stock) }
        ForEach(building.needs.indices, id: \.self) { i in
            let need = building.needs[i]
            Divider()
            HStack {
                Text(need.title).bold()
                Spacer()
                switch need.state {
                case "pending": Text("Pending")
                case "met": Text("Met")
                default: Text("−\((need.cost * 100).formatted(.number.precision(.fractionLength(1)))) pts")
                }
            }
            Text(need.why)
            if let fix = need.fix { Text(fix).fontWeight(.medium) }
            if let point = need.focus {
                Button {
                    session.focusInspection(point)
                    session.inspector.expanded = false
                } label: {
                    Label("Show on map", systemImage: "scope").bold().frame(minHeight: 44)
                }
            }
        }
    }

    @ViewBuilder private var residentsAndWorkers: some View {
        let list = building.people
        if list.isEmpty {
            Text(building.residents ? "Nobody lives here yet." : "Nobody works here yet.")
        } else if building.residents {
            Text("\(list.filter(\.works).count) employed · \(list.filter(\.driving).count) driving")
        } else {
            Text("\(list.filter(\.here).count) at work now")
        }
        let drives = list.compactMap(\.drive)
        if !drives.isEmpty {
            Text("Mean commute · \(ratio(drives.reduce(0, +) / Float(drives.count)))")
        }
        ForEach(list) { person in
            Divider()
            Button { session.inspectPerson(person.id) } label: {
                HStack {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(person.name).bold()
                        Text(person.doing)
                        let feeling = person.feeling.replacingOccurrences(of: "-", with: " ").capitalized
                        Text(feeling + (person.drive.map { " · " + ratio($0) } ?? ""))
                    }
                    Spacer()
                    if person.letter { Image(systemName: "envelope").accessibilityLabel("Open letter") }
                    Image(systemName: "chevron.right")
                }.frame(minHeight: 44).contentShape(Rectangle())
            }
        }
    }

    private func ratio(_ value: Float) -> String {
        value.formatted(.number.precision(.fractionLength(1))) + "× empty roads"
    }
}
