import SwiftUI

struct TownSaveActions: View {
    let slot: Slot
    @ObservedObject var session: Session
    let load: (Source) -> Void
    @State private var copied: String?

    var body: some View {
        VStack(alignment: .leading) {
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
                Text("Save “\(slot.title)” and start on the original map with all tools and tiles, unlimited buildings and free roads and buses. No missions or daily earnings. Exiting or quitting the app discards the sandbox.")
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
    @State private var confirming = false

    var body: some View {
        Button(role: .destructive) { confirming = true } label: {
            Image(systemName: "trash").foregroundStyle(.red)
                .frame(width: 44, height: 48).contentShape(Rectangle())
        }
        .accessibilityLabel("Delete \(slot.title) from this device")
        .alert("Delete “\(slot.title)” from this device?", isPresented: $confirming) {
            Button("Delete local save", role: .destructive) { session.deleteLocal(slot) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This cannot be undone. Changes that haven’t backed up will be lost. Cloud versions stay available. Export first to keep a copy.")
        }
    }
}
