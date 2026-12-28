import SwiftUI

@main
struct RadioletApp: App {
    @StateObject private var player = Player()
    @StateObject private var library = Library.shared

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(player)
                .environmentObject(library)
                .onOpenURL { url in
                    library.received = Share.parse(url)
                    if library.received == nil { library.notice = t("bad_link") + " " + url.absoluteString }
                }
        }
    }
}
