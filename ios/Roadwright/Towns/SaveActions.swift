import SwiftUI

struct TownSaveActions: View {
    let slot: Slot
    @ObservedObject var session: Session
    let load: (Source) -> Void
    @State private var copied: String?

    var body: some View {
        VStack(alignment: .leading) {
            PracticeButton(session: session, load: load) {
                Label("All-tools copy", systemImage: "hammer").capsuleAction()
            }
            Text("Practice in a separate autosave with this layout. Free roads and buses are optional. Sandbox starts fresh and saves nothing.")
                .font(.subheadline)
            ViewThatFits(in: .horizontal) {
                HStack { actions }
                VStack { actions }
            }
            if let copied {
                Text("Saved “\(copied)” below. Autosave stays here.").font(.subheadline)
            }
        }
        .onChange(of: session.slots.count) { before, after in
            // Only a named copy adds a slot while this town stays open.
            if after > before && session.slots.first?.id == slot.id {
                copied = session.slots.dropFirst().first?.title
            } else {
                copied = nil
            }
        }
    }

    @ViewBuilder private var actions: some View {
        SaveCopyButton(slot: slot, session: session)
        SandboxButton(slot: slot, exiting: false, load: load)
    }
}

struct PracticeButton<Content: View>: View {
    @ObservedObject var session: Session
    let load: (Source) -> Void
    @ViewBuilder let label: () -> Content
    @State private var showing = false
    @State private var name = ""
    @State private var freeBuild = true
    @State private var pending: Source?

    var body: some View {
        if let original = session.slots.first, !session.sandbox {
            Button {
                name = session.slots.suggestedName(original.title, copy: true)
                freeBuild = true
                showing = true
            } label: { label() }
            .sheet(isPresented: $showing, onDismiss: {
                if let pending {
                    self.pending = nil
                    load(pending)
                }
            }) {
                NavigationStack {
                    Form {
                        Section {
                            TextField("Copy name", text: $name)
                                .autocorrectionDisabled()
                        } header: {
                            Text("Copy name")
                        } footer: {
                            Text("Choose a unique name up to 48 characters. The copy autosaves on this device. Open “\(original.title)” from your saved games to return.")
                        }
                        Section {
                            Toggle("Free roads and buses", isOn: $freeBuild)
                        } header: {
                            Text("All tools, all tiles, unlimited buildings")
                        } footer: {
                            Text(freeBuild
                                ? "No missions or daily earnings. You can turn Free build off in the town overview."
                                : "Roads and buses cost money. You keep your budget and daily earnings. Missions are off.")
                        }
                        let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
                        let valid = !title.isEmpty && title.utf16.count <= Town.nameLimit && !session.slots.containsName(title)
                        Button {
                            pending = .allTools(name: title, freeBuild: freeBuild)
                            showing = false
                        } label: {
                            Text("Create and open copy").capsuleAction()
                        }
                        .buttonStyle(CardPress())
                        .disabled(!valid || session.loading)
                        .opacity(valid ? 1 : 0.45)
                        .listRowBackground(Color.clear)
                    }
                    .scrollContentBackground(.hidden)
                    .background(paper)
                    .navigationTitle("All-tools copy")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel", systemImage: "xmark") { showing = false }
                                .labelStyle(.iconOnly)
                        }
                    }
                }
                .tint(ink)
                .preferredColorScheme(.light)
            }
        }
    }
}

struct SandboxButton: View {
    let slot: Slot
    let exiting: Bool
    let load: (Source) -> Void
    @State private var confirming = false

    var body: some View {
        Button { confirming = true } label: {
            Label(exiting ? "Exit sandbox" : "Start sandbox", systemImage: exiting ? "arrow.uturn.backward" : "hammer")
                .capsuleAction(primary: exiting)
        }
        .alert(exiting ? "Leave the sandbox?" : "Start a sandbox?", isPresented: $confirming) {
            if exiting {
                Button("Exit sandbox", role: .destructive) { load(.exitSandbox) }
            } else {
                Button("Start sandbox") { load(.sandbox) }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            if exiting {
                Text("Discard everything in this sandbox and return to “\(slot.title)”.")
            } else {
                Text("Save “\(slot.title)” and restart its map with all tools, unlimited buildings and free roads and buses. No missions or earnings. Choose Exit sandbox or quit the app to discard changes and return to “\(slot.title)”.")
            }
        }
    }
}

private struct SaveCopyButton: View {
    let slot: Slot
    @ObservedObject var session: Session
    @State private var naming = false
    @State private var name = ""

    var body: some View {
        Button {
            name = session.slots.suggestedName(slot.title, copy: true)
            naming = true
        } label: {
            Label("Save a copy", systemImage: "doc.on.doc").capsuleAction(primary: false)
        }
        .alert("Save a named copy", isPresented: $naming) {
            TextField("Town name", text: $name)
            Button("Cancel", role: .cancel) {}
            let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
            Button("Save copy") { session.saveCopy(title) }
                .disabled(title.isEmpty || title.utf16.count > Town.nameLimit || session.slots.containsName(title))
        } message: {
            Text("Choose a unique name up to 48 characters. Autosave will continue in “\(slot.title)”.")
        }
    }
}

struct DeleteLocalButton: View {
    let slot: Slot
    let session: Session
    let towns: SavedTowns
    @State private var confirming = false

    var body: some View {
        Button(role: .destructive) { confirming = true } label: {
            Image(systemName: "trash").foregroundStyle(.red)
                .frame(width: 44, height: 48).contentShape(Rectangle())
        }
        .accessibilityLabel("Delete \(slot.title) from this device")
        .alert("Delete “\(slot.title)” from this device?", isPresented: $confirming) {
            Button("Delete local save", role: .destructive) { session.deleteLocal(slot, pictures: towns) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This cannot be undone. Changes that haven’t backed up will be lost. Cloud versions stay available. Export first to keep a copy.")
        }
    }
}
