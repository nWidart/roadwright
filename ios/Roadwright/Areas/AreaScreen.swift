import SwiftUI

struct AreaScreen: View {
    let session: Session
    let expand: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var planner: AreaPlanner?
    @State private var failure: String?

    var body: some View {
        Group {
            if let planner {
                AreaEditor(session: session, expand: expand, planner: planner)
            } else if let failure {
                VStack {
                    Text(failure)
                    Button("Close") { dismiss() }
                }
            } else {
                ProgressView("Opening towns & districts…")
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .foregroundStyle(ink).tint(ink).background(paper)
        .task {
            guard planner == nil else { return }
            do { planner = try await AreaPlanner(report: session.areaReport(), session: session) }
            catch { failure = error.localizedDescription }
        }
    }
}

private struct AreaEditor: View {
    let session: Session
    let expand: () -> Void
    @ObservedObject var planner: AreaPlanner
    @Environment(\.dismiss) private var dismiss
    @State private var details = false
    @State private var busy = false
    @State private var failure: String?
    @State private var size = CGSize.zero
    @Environment(\.scenePhase) private var phase

    @ViewBuilder private var surface: some View {
        #if ORBIT_EXPLORATION
        if planner.orbitEnabled {
            OrbitSurface(session: session, controls: planner.controls, planner: planner)
                // Menu selections, Undo and Fit also change a paused Metal view.
                .onReceive(planner.objectWillChange.receive(on: RunLoop.main)) {
                    planner.controls.view?.refresh()
                }
                .onReceive(planner.controls.$failed) { failed in
                    if failed { planner.orbitEnabled = false }
                }
                .onChange(of: phase) { _, next in
                    if next != .active { planner.controls.view?.finishNavigation() }
                }
        } else {
            AreaMap(session: session, planner: planner)
        }
        #else
        AreaMap(session: session, planner: planner)
        #endif
    }

    var body: some View {
        VStack(spacing: 0) {
            header.padding(.horizontal, 12)
            GeometryReader { geo in
                surface
                    .clipped()
                    .onAppear {
                        guard size == .zero else { return }
                        size = geo.size
                        planner.fit(size, map: session.map)
                    }
                    .onChange(of: geo.size) { _, value in size = value }
                    .overlay(alignment: .top) { mapTools }
                    .overlay(alignment: .bottom) {
                        if let draft = planner.draft {
                            hint(draft.hint)
                        } else if planner.selection == nil {
                            hint("Paint borders to compare jobs and visits. Build homes and roads to grow.")
                        } else {
                            let row = planner.report.region.first { $0.id == planner.selected }
                            if let row {
                                hint("\(row.residents) residents · Report shows jobs and visits")
                            } else {
                                hint("District report · Gold dots mark open markets")
                            }
                        }
                    }
            }
            if let draft = planner.draft {
                brushes(draft).disabled(draft.cursor != nil)
            } else {
                actions
            }
        }
        .font(.subheadline.bold()).lineLimit(1).minimumScaleFactor(0.75)
        .buttonStyle(AreaButton())
        .disabled(busy)
        .overlay { if busy { ProgressView().padding().background(paper, in: Circle()) } }
        .sheet(isPresented: $details) {
            AreaDetails(planner: planner, showTown: { id in
                planner.selected = id
                planner.fit(size, map: session.map, only: id)
                details = false
            }) {
                details = false
                apply(removing: true)
            }
        }
        .alert("Towns & districts", isPresented: Binding(
            get: { failure != nil }, set: { if !$0 { failure = nil } }
        )) {
            Button("OK") { failure = nil }
        } message: { Text(failure ?? "") }
    }

    private var mapTools: some View {
        HStack(spacing: 6) {
            if planner.draft == nil, let map = session.map, map.snapshot.tiles[0] == 1 {
                Button(action: expand) {
                    Label("Map tiles · \(map.landSummary)", systemImage: "square.grid.3x3.square")
                        .padding(.horizontal, 12).frame(minHeight: 44).background(paper, in: Capsule())
                }
            }
            Spacer(minLength: 0)
            #if ORBIT_EXPLORATION
            if !planner.controls.failed, session.map?.snapshot.orbit != nil {
                Button {
                    planner.controls.view?.finishNavigation()
                    planner.orbitEnabled.toggle()
                } label: {
                    Text(planner.orbitEnabled ? "2D" : "3D")
                        .frame(width: 44, height: 44).background(paper, in: Circle())
                }
                .accessibilityLabel(planner.orbitEnabled ? "Switch planner to 2D" : "Switch planner to 3D")
            }
            #endif
            Button { planner.fit(size, map: session.map) } label: {
                Image(systemName: "scope").frame(width: 44, height: 44).background(paper, in: Circle())
            }
            .accessibilityLabel("Fit all areas")
        }
        .padding(8)
        .disabled(planner.draft?.cursor != nil)
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(.caption.bold()).lineLimit(2).multilineTextAlignment(.center)
            .padding(.horizontal, 12).padding(.vertical, 6)
            .background(paper, in: Capsule()).padding(6).allowsHitTesting(false)
    }

    private var header: some View {
        HStack(spacing: 8) {
            if let draft = planner.draft {
                Button("Cancel") { planner.draft = nil }.frame(minHeight: 44)
                Spacer(minLength: 0)
                Button { details = true } label: {
                    VStack(spacing: 1) {
                        Label(draft.area.name.isEmpty ? "Name" : draft.area.name, systemImage: "pencil")
                        Text("Name & market").font(.caption)
                    }.frame(minHeight: 44)
                }
                Spacer(minLength: 0)
                let canSave = !draft.area.cells.isEmpty && draft.plan(in: planner.report).areas != planner.report.areas
                Button("Save") { apply() }
                    .frame(minWidth: 62, minHeight: 44)
                    .background(sun, in: Capsule())
                    .disabled(!canSave)
                    .opacity(canSave ? 1 : 0.45)
            } else {
                Button("Done") { dismiss() }.frame(minHeight: 44)
                Spacer(minLength: 0)
                if let area = planner.selection {
                    Menu {
                        ForEach(planner.report.areas.filter { $0.parent == 0 }) { town in
                            option(town)
                            ForEach(planner.report.areas.filter { $0.parent == town.id }) { child in
                                option(child)
                            }
                        }
                    } label: {
                        Label(area.name, systemImage: "chevron.down").frame(minHeight: 44)
                    }
                    Spacer(minLength: 0)
                    Button { details = true } label: {
                        Label("Report", systemImage: "info.circle").frame(minHeight: 44)
                            .fixedSize(horizontal: true, vertical: false)
                    }.accessibilityLabel("Regional report, markets and area statistics")
                } else {
                    Text("Towns & districts")
                    Spacer()
                    if planner.report.plan != nil {
                        Button("Plan") { details = true }
                            .frame(minWidth: 44, minHeight: 44)
                            .accessibilityLabel("Plan a second town")
                    }
                }
            }
        }
        .disabled(planner.draft?.cursor != nil)
        .padding(.vertical, 3)
    }

    private func option(_ area: MapArea) -> some View {
        Button {
            planner.selected = area.id
            planner.fit(size, map: session.map, only: area.id)
        } label: {
            Text((area.parent == 0 ? "" : "↳ ") + area.name)
        }
    }

    private var actions: some View {
        HStack(spacing: 8) {
            Button("New town") { planner.draft = AreaDraft(report: planner.report, parent: 0) }
                .padding(.horizontal, 10).frame(minHeight: 44).background(sun, in: Capsule())
            if let area = planner.selection {
                if area.parent == 0 {
                    Button("New district") { planner.draft = AreaDraft(report: planner.report, parent: area.id) }
                        .frame(minHeight: 44)
                }
                Button("Edit") {
                    planner.draft = AreaDraft(report: planner.report, parent: area.parent, existing: area)
                }.frame(minWidth: 52, minHeight: 44)
            }
        }.padding(6)
    }

    private func brushes(_ draft: AreaDraft) -> some View {
        HStack(spacing: 3) {
            Button {
                planner.draft?.undo()
                session.cue(.undo)
            } label: {
                Image(systemName: "arrow.uturn.backward").frame(width: 44, height: 44)
            }
            .disabled(!draft.canUndo).opacity(draft.canUndo ? 1 : 0.35)
            .accessibilityLabel("Undo stroke")
            ForEach(AreaDraft.Mode.allCases, id: \.self) { mode in
                Button { planner.draft?.mode = mode } label: {
                    Text(mode.rawValue).frame(minWidth: 44, maxWidth: .infinity, minHeight: 44)
                        .background(mode == draft.mode ? sun : .clear, in: Capsule())
                        .contentShape(Rectangle())
                }
                .accessibilityAddTraits(mode == draft.mode ? .isSelected : [])
            }
            Menu {
                ForEach(AreaDraft.Brush.allCases, id: \.self) { brush in
                    Button(brush.title) {
                        planner.draft?.brush = brush
                        if planner.draft?.mode == .pan { planner.draft?.mode = .paint }
                    }
                }
            } label: {
                HStack(spacing: 3) {
                    Text(draft.brush.title)
                    Image(systemName: "chevron.up").font(.caption2)
                }.frame(width: 76, height: 44)
            }.accessibilityLabel("Brush size").accessibilityValue(draft.brush.title)
        }
        .frame(maxWidth: 420).padding(5)
    }

    private func apply(removing: Bool = false) {
        guard let draft = planner.draft else { return }
        busy = true
        Task {
            defer { busy = false }
            do {
                let report = try await session.applyAreas(draft.plan(in: planner.report, removing: removing))
                planner.refresh(report, select: removing ? draft.area.parent : draft.area.id)
            } catch {
                // A disk error can follow a successful edit. Keep the live map and Undo in sync.
                if session.map?.snapshot.revision != planner.report.revision,
                    let current = try? await session.areaReport()
                {
                    planner.refresh(current, select: draft.area.id)
                }
                failure = error.localizedDescription
            }
        }
    }
}

private struct AreaButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            .opacity(configuration.isPressed ? 0.55 : 1)
    }
}
