import SwiftUI
import UniformTypeIdentifiers

@main
struct RoadwrightApp: App {
    var body: some Scene { WindowGroup { PlayView() } }
}

let ink = Color(red: 0.17, green: 0.2, blue: 0.31)
let paper = Color(red: 1, green: 0.99, blue: 0.96)
let sun = Color(red: 1, green: 0.85, blue: 0.30)

extension View {
    fileprivate func control(_ active: Bool = false) -> some View {
        font(.subheadline.bold()).frame(minWidth: 44, minHeight: 44)
            .background(active ? sun : .clear, in: Capsule())
            .contentShape(Rectangle())
    }
}

struct PlayView: View {
    @StateObject private var session = Session()
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var importing = false
    @State private var exporting = false
    @State private var library = false
    @State private var overview = false
    @State private var catalogue = false
    @State private var roads = false
    @State private var roadGroup: UInt32 = 0
    @State private var bothWays = true
    @State private var category: UInt32 = 0
    @State private var afterLibrary: (() -> Void)?
    @State private var exportName = "Roadwright"

    var body: some View {
        ZStack(alignment: .bottom) {
            TownSurface(session: session).ignoresSafeArea()
            VStack(spacing: 6) {
                if session.loading {
                    ProgressView().padding(8).background(paper, in: Circle())
                } else if session.bar == .play, let reward = session.reward {
                    RewardBanner(reward: reward)
                } else if session.drawing
                    && (session.start == nil || session.preview != nil || session.notice != nil)
                {
                    feedback.font(.caption.bold()).multilineTextAlignment(.center)
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .background(paper, in: Capsule())
                        .frame(maxWidth: 288).allowsHitTesting(false)
                }
                toolbar
            }
            .padding(.bottom, 6)
            .animation(reduceMotion ? nil : .snappy(duration: 0.2), value: session.bar)
        }
        .foregroundStyle(ink)
        .tint(ink)
        .monospacedDigit()
        .task { if session.map == nil { session.load(.resume) } }
        .task(id: session.playing) { await session.play() }
        .task(id: session.reward?.level) {
            guard session.reward != nil else { return }
            try? await Task.sleep(for: .seconds(5))
            if !Task.isCancelled { session.reward = nil }
        }
        .onChange(of: phase) { _, phase in
            if phase != .active {
                session.playing = false
                session.save()
            }
        }
        .sheet(isPresented: Binding(
            get: { session.junction.panel != nil },
            set: { if !$0 { session.junction.panel = nil } }
        )) {
            JunctionPanel(session: session)
        }
        .sheet(isPresented: $overview) {
            TownOverview(session: session)
        }
        .sheet(isPresented: $roads) {
            RoadCatalogue(session: session, category: $roadGroup, bothWays: $bothWays)
        }
        .sheet(isPresented: $catalogue) {
            BuildingCatalogue(session: session, category: $category)
        }
        .sheet(
            isPresented: $library,
            onDismiss: {
                afterLibrary?()
                afterLibrary = nil
            }
        ) { towns }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
            switch result {
            case .success(let url): session.load(.file(url))
            case .failure(let error): session.error = error.localizedDescription
            }
        }
        .onChange(of: session.document != nil) { _, ready in exporting = ready }
        .fileExporter(
            isPresented: $exporting, document: session.document, contentType: .json,
            defaultFilename: exportName
        ) { result in
            session.document = nil
            if case .failure(let error) = result { session.error = error.localizedDescription }
        }
        .onChange(of: exporting) { _, shown in if !shown { session.document = nil } }
        .alert(
            "Roadwright",
            isPresented: Binding(get: { session.error != nil }, set: { _ in session.error = nil })
        ) {
            Button("OK") { session.error = nil }
        } message: {
            Text(session.error ?? "")
        }
    }

    private var hasSelection: Bool {
        session.start != nil || session.selection != nil || session.roadPin != nil || session.layout.preview != nil
    }

    // Keep the first two hit areas stationary. Only the space to their
    // right changes when a menu opens or a street is being drawn.
    private var toolbar: some View {
        HStack(spacing: 2) {
            Button {
                if session.drawing {
                    if hasSelection { session.clearStart() } else { session.stopDrawing() }
                } else {
                    session.toggleMenu()
                }
            } label: {
                Image(
                    systemName: session.bar == .play
                        ? "line.3.horizontal" : hasSelection ? "chevron.left" : "xmark"
                ).control()
            }
            .accessibilityLabel(session.bar == .play ? "Menu" : hasSelection ? "Back" : "Close")
            Button {
                session.undo()
            } label: {
                Image(systemName: "arrow.uturn.backward").control().opacity(session.canUndo ? 1 : 0.32)
            }
            .disabled(!session.canUndo).accessibilityLabel("Undo")
            Divider().frame(height: 22).padding(.horizontal, 3)
            HStack(spacing: 4) {
                switch session.bar {
                case .play: playActions
                case .menu: menuActions
                case .street, .layout: streetActions
                case .junction:
                    HStack {
                        JunctionIcon().frame(width: 18, height: 18)
                        Text("Junctions").font(.caption.bold())
                    }
                    Spacer(minLength: 0)
                    Button { session.stopDrawing() } label: {
                        Text("Done").padding(.horizontal, 12).control(true)
                    }
                case .building: buildingActions
                }
            }
            .frame(maxWidth: .infinity)
            .id(session.bar)
            .transition(.opacity.combined(with: .scale(scale: 0.96)))
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .frame(maxWidth: 346)
        .padding(4)
        .background(paper, in: Capsule())
        .shadow(color: ink.opacity(0.22), radius: 5, y: 2)
        .disabled(session.loading)
        .buttonStyle(.plain)
    }

    @ViewBuilder private var playActions: some View {
        if let status = session.status {
            Button {
                session.playing.toggle()
                if !session.playing { session.save() }
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: session.playing ? "pause.fill" : "play.fill")
                    VStack(alignment: .leading, spacing: 0) {
                        Text("$\(status.budget)").font(.caption.bold())
                        ViewThatFits(in: .horizontal) {
                            Text(status.clock).fixedSize()
                            Text(status.clock.replacingOccurrences(of: "Day ", with: "D")).fixedSize()
                            Text(status.clock.suffix(5))
                        }.font(.caption2).accessibilityLabel(status.clock)
                    }
                }.control()
            }.accessibilityLabel(session.playing ? "Pause" : "Play")
            Spacer(minLength: 0)
            Button { session.junctions() } label: {
                JunctionIcon().frame(width: 23, height: 23).control()
            }.accessibilityLabel("Junctions")
            buildingMenu
            Button {
                roads = true
            } label: {
                Text("Roads").padding(.horizontal, 7).control(true)
            }
        } else {
            Button("Towns") { library = true }.frame(minHeight: 44)
        }
    }

    private var menuActions: some View {
        Group {
            Button {
                library = true
            } label: {
                Image(systemName: "folder").control()
            }
            .accessibilityLabel("Towns")
            Spacer(minLength: 0)
            Button {
                overview = true
            } label: {
                Image(systemName: "chart.bar.fill").control()
            }
            .disabled(session.status == nil).accessibilityLabel("Town overview")
            Spacer(minLength: 0)
            Button {
                session.camera = nil
                session.save()
            } label: {
                Image(systemName: "scope").control()
            }
            .disabled(session.map == nil).accessibilityLabel("Fit town")
            Spacer(minLength: 0)
            Button {
                session.save()
            } label: {
                Image(systemName: session.saved ? "checkmark.circle" : "tray.and.arrow.down").control()
            }.disabled(session.map == nil).accessibilityLabel(session.saved ? "Saved" : "Save")
        }
    }

    private var roadLabel: String {
        if let choice = session.layoutChoice { return choice.name }
        if session.roadMode == .reshape { return "Reshape" }
        let road = session.road
        guard road.divided else { return road.name }
        let name = road.name.replacingOccurrences(of: "Three-lane ", with: "").capitalized
        return session.paired ? "\(name) \(road.forward)+\(road.forward)" : "\(name) \(road.forward) ↑"
    }

    private var roadBudget: String {
        let cash = "$\(session.status?.budget ?? 0)"
        return session.roadMode == .upgrade ? "Upgrade · \(cash)" : cash
    }

    @ViewBuilder private var streetActions: some View {
        Button {
            roads = true
        } label: {
            HStack(spacing: 3) {
                VStack(spacing: 1) {
                    Text(roadLabel).font(.caption.bold()).lineLimit(2).minimumScaleFactor(0.8)
                    Text(roadBudget).font(.caption2)
                }
                Image(systemName: "chevron.up").font(.caption2.bold())
            }.control()
        }
        .accessibilityLabel(roadLabel)
        .accessibilityValue(roadBudget)
        Spacer(minLength: 0)
        if session.layoutChoice != nil {
            Button { session.buildLayout() } label: {
                Text("Build").padding(.horizontal, 14).control(session.layout.canBuild)
                    .opacity(session.layout.canBuild ? 1 : 0.4)
            }
            .disabled(!session.layout.canBuild)
        } else {
            Button {
                session.stopDrawing()
            } label: {
                Text("Done").padding(.horizontal, 15).control(true)
            }
        }
    }

    private func buildingName(_ tool: BuildingTool) -> String {
        switch tool {
        case .place(let model):
            let item = session.choices[Int(model)]
            return item.shortName + (item.remaining.map { " ×\($0)" } ?? "")
        case .move: return "Move"
        case .remove: return "Remove"
        }
    }

    private var buildingMenu: some View {
        Button {
            catalogue = true
        } label: {
            if let tool = session.buildingTool {
                HStack(spacing: 4) {
                    Text(buildingName(tool)).font(.caption.bold()).lineLimit(2)
                    Image(systemName: "chevron.up").font(.caption2.bold())
                }.control()
            } else {
                Image(systemName: "house.fill").control()
            }
        }
        .accessibilityLabel(session.buildingTool.map(buildingName) ?? "Buildings")
    }

    @ViewBuilder private var buildingActions: some View {
        buildingMenu
        Spacer(minLength: 0)
        if session.buildingTool == .remove && session.selection != nil {
            Button {
                session.removeSelected()
            } label: {
                Text("Remove").padding(.horizontal, 10).control().foregroundStyle(.white)
                    .background(Color(red: 0.72, green: 0.16, blue: 0.14), in: Capsule())
            }.accessibilityLabel("Confirm removal")
        } else {
            Button {
                session.stopDrawing()
            } label: {
                Text("Done").padding(.horizontal, 12).control(true)
            }
        }
    }

    private func buildingHint(_ tool: BuildingTool) -> String {
        if let site = session.site { return site.note }
        if let notice = session.notice { return notice }
        switch tool {
        case .place(let model):
            let choice = session.choices[Int(model)]
            if choice.remaining == 0 { return "None left · Choose another building" }
            return choice.remaining == nil
                ? "Unlimited · Hold to preview · Lift to place" : "Hold to preview · Release beside a road"
        case .move:
            return session.selection == nil ? "Tap a building to move" : "Choose a new spot beside a road"
        case .remove:
            guard let selected = session.selection else { return "Tap a building to inspect it before removal" }
            let choice = session.choices[Int(selected.plot.model)]
            let consequence = choice.kind == 0 ? "Residents will leave town." : "Workers will lose their jobs."
            return "Remove \(choice.name.lowercased())? \(consequence)"
        }
    }

    private func quote(_ note: String, _ cost: Int32, _ allowed: Bool) -> some View {
        Text(allowed ? "\(note) · $\(cost)" : note)
            .foregroundStyle(allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
    }

    @ViewBuilder private var feedback: some View {
        if let choice = session.layoutChoice {
            if let draft = session.layout.preview {
                quote(draft.note, draft.cost, draft.allowed)
            } else {
                Text(choice.hint)
            }
        } else if session.bar == .junction {
            Text(session.map?.snapshot.junctions.isEmpty == true
                ? "Join three roads to make a junction"
                : session.notice ?? "Tap a ring to edit the junction")
        } else if let tool = session.buildingTool {
            Text(buildingHint(tool))
                .foregroundStyle(session.site?.allowed == false || session.notice != nil ? Color.red : ink)
        } else if session.roadMode != .draw {
            Text(session.roadHint)
                .foregroundStyle(session.roadRefused ? Color(red: 0.6, green: 0.12, blue: 0.1) : ink)
        } else if let draft = session.preview {
            quote(draft.note, draft.cost, draft.allowed)
        } else if let notice = session.notice {
            Text(notice)
        } else {
            let hint = session.paired ? "Tap the centre of the divided highway" :
                session.road.backward == 0 ? "Draw in the direction of traffic" :
                "Tap the start · Tap to extend · Drag to bend"
            Text(session.target?.note ?? hint)
        }
    }

    private var towns: some View {
        NavigationStack {
            List {
                if let status = session.status {
                    Label(
                        "\(status.people) people · \(status.clock) · $\(status.budget)", systemImage: "person.2"
                    )
                }
                Button {
                    afterLibrary = { importing = true }
                    library = false
                } label: {
                    Label("Import web town", systemImage: "square.and.arrow.down")
                }
                Button {
                    library = false
                    session.load(.example)
                } label: {
                    Label("New river crossing", systemImage: "plus")
                }
                Section("On this device") {
                    ForEach(session.slots) { slot in
                        HStack {
                            Button {
                                library = false
                                if slot.id != session.slots.first?.id || session.map == nil {
                                    session.load(.slot(slot.id))
                                }
                            } label: {
                                VStack(alignment: .leading) {
                                    Text(slot.title)
                                    if slot.id == session.slots.first?.id && session.map != nil {
                                        Label("Current town", systemImage: "checkmark").font(.caption)
                                    } else if let created = slot.created {
                                        Text(created.formatted()).font(.caption).foregroundStyle(.secondary)
                                    }
                                }
                            }
                            Spacer()
                            Button {
                                afterLibrary = {
                                    exportName = slot.title
                                    session.export(slot.id)
                                }
                                library = false
                            } label: {
                                Image(systemName: "square.and.arrow.up").frame(width: 44, height: 44)
                            }
                            .accessibilityLabel("Export \(slot.title)")
                        }.buttonStyle(.borderless)
                    }
                }
            }
            .navigationTitle("Towns")
            .toolbar { Button("Done") { library = false } }
        }
    }
}
