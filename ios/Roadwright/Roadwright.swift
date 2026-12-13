import SwiftUI
import UniformTypeIdentifiers

@main
struct RoadwrightApp: App {
    var body: some Scene { WindowGroup { PlayView() } }
}

private let ink = Color(red: 0.17, green: 0.2, blue: 0.31)
private let paper = Color(red: 1, green: 0.99, blue: 0.96)
private let sun = Color(red: 1, green: 0.85, blue: 0.30)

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
    @State private var afterLibrary: (() -> Void)?
    @State private var exportName = "Roadwright"

    var body: some View {
        ZStack(alignment: .bottom) {
            TownSurface(session: session).ignoresSafeArea()
            VStack(spacing: 6) {
                if session.loading {
                    ProgressView().padding(8).background(paper, in: Circle())
                } else if session.drawing {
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
        .onChange(of: phase) { _, phase in
            if phase != .active {
                session.playing = false
                session.save()
            }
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
            "Roadwright", isPresented: Binding(get: { session.error != nil }, set: { _ in session.error = nil })
        ) {
            Button("OK") { session.error = nil }
        } message: {
            Text(session.error ?? "")
        }
    }

    // Keep the first two hit areas stationary. Only the space to their
    // right changes when a menu opens or a street is being drawn.
    private var toolbar: some View {
        HStack(spacing: 2) {
            Button {
                if session.drawing { session.back() } else { session.toggleMenu() }
            } label: {
                Image(
                    systemName: session.bar == .play
                        ? "line.3.horizontal" : session.start == nil ? "xmark" : "chevron.left"
                ).control()
            }
            .accessibilityLabel(session.bar == .play ? "Menu" : session.start == nil ? "Close" : "Back")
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
                case .street: streetActions
                }
            }
            .frame(maxWidth: .infinity)
            .id(session.bar)
            .transition(.opacity.combined(with: .scale(scale: 0.96)))
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .frame(maxWidth: 286)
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
                        Text(status.clock).font(.caption2)
                    }
                }.control()
            }.accessibilityLabel(session.playing ? "Pause" : "Play")
            Spacer(minLength: 0)
            Button {
                session.street(aim: session.aiming)
            } label: {
                Text("Street").padding(.horizontal, 15).control(true)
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

    private var streetActions: some View {
        Group {
            Button {
                session.street(aim: !session.aiming)
            } label: {
                Label(session.aiming ? "Aim" : "Draw", systemImage: session.aiming ? "scope" : "pencil").control()
            }.accessibilityHint("Switches controls and clears this draft")
            Spacer(minLength: 0)
            if session.aiming && session.start == nil {
                Button {
                    session.startStreet()
                } label: {
                    Text("Start").padding(.horizontal, 16).control(true)
                }
                .disabled(session.target?.allowed != true)
            } else {
                Button {
                    session.build()
                } label: {
                    Text("Build").padding(.horizontal, 16).control(true)
                }
                .disabled(session.preview?.allowed != true)
            }
        }
    }

    @ViewBuilder private var feedback: some View {
        if let draft = session.preview {
            Text(draft.allowed ? "\(draft.note) · $\(draft.cost)" : draft.note)
                .foregroundStyle(draft.allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
        } else if session.aiming {
            Text(session.start == nil ? session.target?.note ?? "Slide to aim" : "Aim at the other end")
        } else {
            Text(session.start == nil ? "Drag a street or tap its start" : "Tap the other end")
        }
    }

    private var towns: some View {
        NavigationStack {
            List {
                if let status = session.status {
                    Label("\(status.people) people · \(status.clock) · $\(status.budget)", systemImage: "person.2")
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
