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
    fileprivate func panel() -> some View {
        padding(8).background(paper, in: RoundedRectangle(cornerRadius: 16))
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(ink.opacity(0.35)))
            .shadow(color: ink.opacity(0.18), radius: 5, y: 3)
    }

    fileprivate func control(_ active: Bool = false) -> some View {
        font(.subheadline.bold()).padding(.horizontal, 12).frame(minWidth: 44, minHeight: 44)
            .background(active ? sun : ink.opacity(0.06), in: RoundedRectangle(cornerRadius: 10))
            .contentShape(Rectangle())
    }
}

struct PlayView: View {
    @StateObject private var session = Session()
    @Environment(\.scenePhase) private var phase
    @Environment(\.verticalSizeClass) private var verticalSize
    @State private var importing = false
    @State private var exporting = false
    @State private var library = false
    @State private var afterLibrary: (() -> Void)?
    @State private var exportName = "Roadwright"

    var body: some View {
        ZStack {
            TownSurface(session: session).ignoresSafeArea()
            VStack(spacing: 6) {
                header.frame(maxWidth: verticalSize == .compact ? 340 : 550)
                    .frame(maxWidth: .infinity, alignment: verticalSize == .compact ? .leading : .center)
                Spacer(minLength: 0)
                if session.loading { ProgressView().panel() }
                if session.map != nil {
                    controls.frame(maxWidth: verticalSize == .compact ? 310 : 440)
                        .frame(maxWidth: .infinity, alignment: verticalSize == .compact ? .trailing : .center)
                }
            }
            .padding(.horizontal, 12).padding(.vertical, 6)
            .disabled(session.loading)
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

    private var header: some View {
        HStack(spacing: 10) {
            Button {
                session.playing = false
                library = true
            } label: {
                Image(systemName: "folder.fill").control()
            }.accessibilityLabel("Towns")
            VStack(alignment: .leading, spacing: 3) {
                Text(session.slots.first?.title ?? "Roadwright").font(.headline).lineLimit(1)
                if let status = session.status { Text(status.clock).font(.caption) }
            }
            Spacer(minLength: 0)
            if let status = session.status {
                VStack(alignment: .trailing, spacing: 3) {
                    Text("$\(status.budget)").font(.headline)
                    Label("\(status.people)", systemImage: "person.2.fill").font(.caption)
                }
                Button {
                    session.playing.toggle()
                    if !session.playing { session.save() }
                } label: {
                    Image(systemName: session.playing ? "pause.fill" : "play.fill").control(session.playing)
                }
                .disabled(session.drawing).accessibilityLabel(session.playing ? "Pause" : "Play")
            }
        }.panel()
    }

    private var controls: some View {
        VStack(spacing: 8) {
            if session.drawing {
                HStack(spacing: 4) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Street").font(.headline)
                        Text("30 km/h · 1 + 1").font(.caption)
                    }
                    Spacer()
                    ForEach([true, false], id: \.self) { aim in
                        Button {
                            if session.aiming != aim { session.street(aim: aim) }
                        } label: {
                            Text(aim ? "Aim" : "Draw").control(session.aiming == aim)
                        }
                        .accessibilityAddTraits(session.aiming == aim ? .isSelected : [])
                    }
                }
                Divider()
                VStack(spacing: 2) { feedback }.font(.subheadline.weight(.medium)).multilineTextAlignment(.center)
                    .frame(minHeight: 34)
                HStack {
                    Button {
                        session.back()
                    } label: {
                        Label(
                            session.start == nil ? "Close" : "Back",
                            systemImage: session.start == nil ? "xmark" : "chevron.left"
                        ).control()
                    }
                    Spacer()
                    if session.aiming && session.start == nil {
                        Button {
                            session.startStreet()
                        } label: {
                            Label("Start", systemImage: "scope").control(true)
                        }.disabled(session.target?.allowed != true)
                    } else {
                        Button {
                            if let draft = session.preview { session.edit(draft.id) }
                        } label: {
                            Label("Build", systemImage: "checkmark").control(true)
                        }
                        .disabled(session.preview?.allowed != true)
                    }
                }
            } else {
                HStack(spacing: 6) {
                    Button {
                        session.street(aim: session.aiming)
                    } label: {
                        Label("Street", systemImage: "road.lanes").control(true)
                    }
                    Spacer(minLength: 0)
                    Button {
                        session.edit(nil)
                    } label: {
                        Image(systemName: "arrow.uturn.backward").control()
                    }
                    .disabled(session.status?.canUndo != true).accessibilityLabel("Undo")
                    Button {
                        session.camera = nil
                        session.save()
                    } label: {
                        Image(systemName: "scope").control()
                    }
                    .accessibilityLabel("Fit town")
                    Button {
                        session.save()
                    } label: {
                        Image(systemName: session.saved ? "checkmark.circle" : "tray.and.arrow.down").control()
                    }.accessibilityLabel(session.saved ? "Saved" : "Save")
                }
            }
        }.panel()
    }

    @ViewBuilder private var feedback: some View {
        if let draft = session.preview {
            Text(draft.allowed ? "\(draft.note) · $\(draft.cost)" : draft.note)
                .foregroundStyle(draft.allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
        } else if session.aiming {
            if session.start != nil {
                Text("Move the map to aim at the other end.")
            } else {
                Text("Slide the map or tap to aim")
                if let target = session.target {
                    Text(target.note).font(.caption.bold())
                        .foregroundStyle(target.allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
                }
            }
        } else {
            Text(session.start == nil ? "Drag a street or tap its start point." : "Tap the other end to preview.")
        }
    }

    private var towns: some View {
        NavigationStack {
            List {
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
