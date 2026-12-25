import SwiftUI

/// The pages of the website that a player needs within reach in the app.
enum WebPage {
    static let privacyPolicy = URL(string: "https://playroadwright.com/privacy/")!
    static let deleteAccount = URL(string: "https://playroadwright.com/delete-account/")!
}

/// A row of a settings card that opens a web page.
struct PageLink: View {
    let title: String
    let page: URL

    var body: some View {
        Link(destination: page) {
            HStack {
                Text(title)
                Spacer()
                Image(systemName: "arrow.up.right").font(.caption.bold()).accessibilityHidden(true)
            }
            .frame(minHeight: 44).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
