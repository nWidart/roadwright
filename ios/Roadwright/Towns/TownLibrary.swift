import SwiftUI

enum TownPage: Hashable {
    case device, cloud
}

struct TownLibrary: View {
    @ObservedObject var session: Session
    @ObservedObject var cloud: CloudSaves
    @State var page: TownPage
    let importTown: () -> Void
    let export: (Slot) -> Void
    @State private var renaming = false
    @State private var name = ""
    @State private var deleting: Slot?
    @State private var towns: SavedTowns
    @Environment(\.dismiss) private var dismiss

    init(session: Session, cloud: CloudSaves, page: TownPage, importTown: @escaping () -> Void,
         export: @escaping (Slot) -> Void) {
        self.session = session
        self.cloud = cloud
        self.importTown = importTown
        self.export = export
        _page = State(initialValue: page)
        _towns = State(initialValue: SavedTowns.library(session))
    }

    private var current: Slot? { session.map == nil ? nil : session.slots.first }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if session.sandbox, let slot = current {
                    VStack(alignment: .leading, spacing: 16) {
                        Text("Sandbox").font(.title2.bold())
                        Text("Nothing here is saved or backed up. Exit to return to “\(slot.title)”.")
                        SandboxButton(slot: slot, exiting: true, load: load)
                    }
                    .padding(18)
                } else {
                    library
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
            .onChange(of: cloud.user?.id) { _, id in page = id == nil ? .device : .cloud }
            .background(paper)
            .navigationTitle("Towns")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if cloud.user != nil && !session.sandbox {
                    ToolbarItem(placement: .topBarLeading) {
                        Button { cloud.sync(session) } label: {
                            Image(systemName: "arrow.clockwise")
                        }
                        .disabled(cloud.busy).accessibilityLabel("Sync now")
                    }
                }
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
        }
        .tint(ink)
        .foregroundStyle(ink)
        .buttonStyle(CardPress())
        .preferredColorScheme(.light)
        .presentationBackground(paper)
        .presentationDragIndicator(.visible)
    }

    private var library: some View {
        VStack(spacing: 0) {
            if cloud.user != nil {
                Picker("Towns", selection: $page) {
                    Text("On device").tag(TownPage.device)
                    Text("Cloud saves").tag(TownPage.cloud)
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, 18).padding(.vertical, 8)
            }
            if page == .cloud, let user = cloud.user {
                CloudLibrary(cloud: cloud, session: session, user: user) { dismiss() }
            } else {
                localTowns
            }
        }
        .onAppear { cloud.sync(session) }
        .task { await towns.clean(session.slots) }
    }

    private var localTowns: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let current, let status = session.status {
                    activeTown(current, status)
                }
                if cloud.user == nil {
                    CloudAccount(cloud: cloud, session: session)
                } else if let notice = cloud.notice {
                    Text(notice).font(.subheadline)
                }
                ViewThatFits(in: .horizontal) {
                    HStack { actions }
                    VStack { actions }
                }
                let others = session.slots.dropFirst(current == nil ? 0 : 1)
                if !others.isEmpty {
                    Text("On this device").font(.headline).padding(.top, 8)
                    if current == nil {
                        Text("If a town won’t open, use its share button to recover the original file.")
                            .font(.subheadline)
                    }
                    LazyVStack(alignment: .leading, spacing: 14) {
                        ForEach(others) { slot in
                            savedTown(slot)
                        }
                    }
                } else if cloud.user == nil {
                    Text("New games and imports are saved separately on this device.")
                        .font(.subheadline).foregroundStyle(ink.opacity(0.75))
                }
            }
            .padding(18)
        }
        // A row can leave the screen while its question is open.
        .alert(
            "Delete “\(deleting?.title ?? "")” from this device?",
            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), presenting: deleting
        ) { slot in
            Button("Delete local save", role: .destructive) { session.deleteLocal(slot, pictures: towns) }
            Button("Cancel", role: .cancel) {}
        } message: { _ in
            Text("This cannot be undone. Changes that haven’t backed up will be lost. Cloud versions stay available. Export first to keep a copy.")
        }
    }

    @ViewBuilder private var actions: some View {
        NavigationLink {
            NewGame(slots: session.slots, start: load)
        } label: {
            Label("New game", systemImage: "plus").capsuleAction()
        }
        Button(action: importTown) {
            Label(cloud.user == nil ? "Import" : "Upload file", systemImage: "square.and.arrow.down").capsuleAction(primary: false)
        }
        .accessibilityLabel(cloud.user == nil ? "Import web town" : "Upload file")
    }

    private func load(_ source: Source) {
        dismiss()
        session.load(source)
    }

    private func activeTown(_ slot: Slot, _ status: Status) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack {
                Label("Current town", systemImage: "checkmark.circle.fill").font(.subheadline.bold())
                Spacer()
                Button {
                    name = slot.title
                    renaming = true
                } label: {
                    Image(systemName: "pencil").frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Rename town")
                .alert("Rename town", isPresented: $renaming) {
                    TextField("Town name", text: $name)
                    Button("Cancel", role: .cancel) {}
                    let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
                    Button("Save") { session.rename(name) }
                        .disabled(title.isEmpty || title.utf16.count > Town.nameLimit)
                } message: {
                    Text("Up to 48 characters. Some symbols count twice.")
                }
            }
            BesidePicture {
                if let map = session.map { ActiveTownPicture(map: map) }
                VStack(alignment: .leading, spacing: 4) { title(slot) }
            }
            if session.choices.first?.remaining != nil {
                Text("Campaign · Missions and tool unlocks").font(.subheadline)
            } else {
                Text("Unlimited buildings · Missions off").font(.subheadline)
            }
            let size = session.store.bytes(slot)
            let notes = townFileNotes(people: status.people, bytes: UInt64(size ?? 0))
            Text(notes.people + (size == nil ? "" : " · " + notes.size)
                 + " · \(status.clock) · \(status.budgetLabel)")
                .font(.subheadline).monospacedDigit()
            ViewThatFits(in: .horizontal) {
                HStack { resume; keep(slot) }
                VStack(alignment: .leading) { resume; HStack { keep(slot) } }
            }
            .padding(.top, 5)
            TownSaveActions(slot: slot, session: session, load: load)
            if let owner = cloud.user?.id {
                BackupControl(slot: slot, owner: owner, session: session)
            }
        }
        .padding(16)
        .catalogueCard(false)
    }

    private var resume: some View {
        Button {
            if session.bar == .menu { session.toggleMenu() }
            dismiss()
        } label: {
            Label("Resume", systemImage: "play.fill").capsuleAction(primary: false)
        }
    }

    @ViewBuilder private func keep(_ slot: Slot) -> some View {
        Button { session.save() } label: {
            Image(systemName: session.saved ? "checkmark.circle" : "tray.and.arrow.down")
                .frame(width: 48, height: 48).contentShape(Rectangle())
        }
        .accessibilityLabel(session.saved ? "Saved" : "Save")
        .accessibilityHint("Save this town now")
        share(slot)
    }

    private func savedTown(_ slot: Slot) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                Button { load(.slot(slot.id)) } label: {
                    SavedTownLabel(slot: slot, towns: towns) {
                        title(slot)
                        if let created = slot.created {
                            Text(created.formatted(date: .abbreviated, time: .shortened))
                                .font(.caption).foregroundStyle(ink.opacity(0.72))
                        }
                    }
                    .frame(maxWidth: .infinity, minHeight: 72, alignment: .leading)
                    .padding(.vertical, 12).padding(.leading, 12)
                    .contentShape(Rectangle())
                }
                .accessibilityHint("Open this town")
                share(slot)
                if slot.id != session.slots.first?.id {
                    Button(role: .destructive) { deleting = slot } label: {
                        Image(systemName: "trash").foregroundStyle(.red)
                            .frame(width: 44, height: 48).contentShape(Rectangle())
                    }
                    .accessibilityLabel("Delete \(slot.title) from this device")
                    .padding(.trailing, 8)
                }
            }
            if let owner = cloud.user?.id {
                BackupControl(slot: slot, owner: owner, session: session)
                    .padding(.horizontal, 16).padding(.bottom, 12)
            }
        }
        .catalogueCard(false)
    }

    @ViewBuilder private func title(_ slot: Slot) -> some View {
        Text(slot.title).font(.title3.bold())
        if let map = slot.mapTitle, map != slot.title {
            Text(map).font(.subheadline).foregroundStyle(ink.opacity(0.75))
        }
    }

    private func share(_ slot: Slot) -> some View {
        Button { export(slot) } label: {
            Image(systemName: "square.and.arrow.up").font(.body.bold())
                .frame(width: 48, height: 48).contentShape(Rectangle())
        }
        .accessibilityLabel("Export \(slot.title)")
    }
}
