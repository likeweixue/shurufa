import AppKit
import InputMethodKit

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var server: IMKServer?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let bundle = Bundle.main
        let name = bundle.infoDictionary?["InputMethodConnectionName"] as? String
            ?? "shurufa_connection"
        let identifier = bundle.bundleIdentifier ?? "org.shurufa.inputmethod"
        server = IMKServer(name: name, bundleIdentifier: identifier)
        NSApp.setActivationPolicy(.accessory)
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.run()
