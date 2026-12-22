import SwiftUI

struct LettersLink: View {
    @ObservedObject var session: Session
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let mail = session.letters
        // The largest text sizes leave no room for two columns.
        let line = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout())
        if let next = mail.next {
            Button {
                session.nextLetter()
                dismiss()
            } label: {
                HStack {
                    line {
                        Label(mail.open.count == 1 ? "1 letter" : "\(mail.open.count) letters",
                              systemImage: "envelope.fill").bold()
                        Text("Next · " + next.said.prefix { $0 != ":" })
                            .frame(maxWidth: .infinity, alignment: typeSize.isAccessibilitySize ? .leading : .trailing)
                    }
                    Image(systemName: "chevron.right").font(.caption.bold())
                }.frame(minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityHint("Show the next resident letter on the map")
        }
        ForEach(mail.thanks.indices, id: \.self) { i in
            let heart = mail.thanks[i]
            Button {
                session.readMark(.heart(heart))
                dismiss()
            } label: {
                HStack {
                    Label("Thanks from " + heart.said.prefix { $0 != ":" }, systemImage: "heart.fill")
                    Spacer()
                    if heart.paid > 0 { Text(dollars(Int(heart.paid))).bold() }
                    Image(systemName: "chevron.right").font(.caption.bold())
                }.frame(minHeight: 44).contentShape(Rectangle())
            }
        }
    }
}

struct LetterDetails: View {
    let session: Session
    let letter: ResidentLetter

    var body: some View {
        let words = letter.said.split(separator: ": ", maxSplits: 1).last ?? ""
        Label {
            Text("“\(words.prefix(1).uppercased())\(words.dropFirst())”")
                .font(.subheadline.weight(.medium)).fixedSize(horizontal: false, vertical: true)
        } icon: {
            Image(systemName: "envelope.fill")
        }
        Text(letter.guidance).fixedSize(horizontal: false, vertical: true)
        if letter.needed > 0 {
            VStack(alignment: .leading, spacing: 5) {
                ProgressView(value: Double(letter.quick), total: Double(letter.needed)) {
                    Text("\(letter.quick) of \(letter.needed) quick drives in a row").bold()
                }.tint(ink)
                Text("A quick drive takes at most \(letter.quickLimit.formatted())× the time on empty roads. Late starts don’t count.")
                Text("Latest drive · \(letter.latest.formatted(.number.precision(.fractionLength(0)))) s")
                if letter.reward > 0 {
                    Text("Answering pays \(dollars(Int(letter.reward), signed: false)).").bold()
                }
            }
        }
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) { actions }.fixedSize(horizontal: true, vertical: false)
            VStack(alignment: .leading, spacing: 0) { actions }
        }
        .fontWeight(.semibold)
        .buttonStyle(.bordered)
        .tint(ink)
        Divider()
    }

    @ViewBuilder private var actions: some View {
        Button {
            session.stopFollowing()
            session.focusInspection(letter.pin)
            session.inspector.expanded = false
        } label: { Label("Pin", systemImage: "scope").frame(minHeight: 30) }
            .accessibilityLabel("Show the problem on the map")
        Button { session.showLetterHome(letter) } label: {
            Label("Home", systemImage: "house.fill").frame(minHeight: 30)
        }
        if session.letters.open.count > 1 {
            Button(action: session.nextLetter) {
                Label("Next", systemImage: "envelope").frame(minHeight: 30)
            }.accessibilityLabel("Next letter")
        }
    }
}

struct ThanksCard: View {
    let session: Session
    let heart: LetterThanks

    var body: some View {
        HStack(alignment: .top) {
            Image(systemName: "heart.fill").foregroundStyle(.pink)
            VStack(alignment: .leading, spacing: 4) {
                Text(heart.said)
                if heart.paid > 0 { Text("\(dollars(Int(heart.paid))) paid").bold() }
            }
            Button(action: session.dismissInspection) {
                Image(systemName: "xmark").frame(width: 44, height: 44)
            }.accessibilityLabel("Close thank-you")
        }
        .font(.subheadline).padding(12)
        .background(paper, in: RoundedRectangle(cornerRadius: 22))
        .frame(maxWidth: 370).padding(.horizontal, 8)
    }
}
