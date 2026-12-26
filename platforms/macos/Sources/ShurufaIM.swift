import AppKit
import InputMethodKit

/// macOS InputMethodKit 宿主：将键盘事件转发给 Rust 核心引擎，并管理预编辑与候选窗口。
final class ShurufaInputController: IMKInputController {
    private var engine: UnsafeMutableRawPointer?
    private var candidateWindow: NSWindow?
    private var candidateLabel: NSTextField?
    private var isComposing = false

    override init!(server: IMKServer!, delegate: Any!, client inputClient: Any!) {
        super.init(server: server, delegate: delegate, client: inputClient)
        engine = shurufa_engine_new(nil)
        setupCandidateWindow()
    }

    deinit {
        if let engine = engine {
            shurufa_engine_free(engine)
        }
    }

    private func setupCandidateWindow() {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 420, height: 36),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        window.level = .floating
        window.isOpaque = false
        window.backgroundColor = NSColor.windowBackgroundColor.withAlphaComponent(0.96)
        window.hasShadow = true

        let label = NSTextField(labelWithString: "")
        label.font = NSFont.systemFont(ofSize: 15)
        label.textColor = .labelColor
        label.frame = NSRect(x: 10, y: 8, width: 400, height: 22)
        window.contentView?.addSubview(label)

        candidateWindow = window
        candidateLabel = label
    }

    private func bufferText() -> String {
        guard let engine = engine else { return "" }
        var buf = [UInt8](repeating: 0, count: 256)
        let len = shurufa_buffer(engine, &buf, buf.count)
        return len > 0 ? String(decoding: buf[0..<len], as: UTF8.self) : ""
    }

    private func commitText(_ text: String, client: Any!) {
        guard let inputClient = client as? IMKTextInput else { return }
        inputClient.insertText(
            text,
            replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
        )
    }

    private func updatePreedit(client: Any!) {
        guard let inputClient = client as? IMKTextInput else { return }
        let text = bufferText()
        if text.isEmpty {
            inputClient.setMarkedText(
                "",
                selectionRange: NSRange(location: 0, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
            )
            isComposing = false
            hideCandidates()
        } else {
            let attrs: [NSAttributedString.Key: Any] = [
                .underlineStyle: NSUnderlineStyle.single.rawValue,
                .underlineColor: NSColor.secondaryLabelColor,
            ]
            inputClient.setMarkedText(
                NSAttributedString(string: text, attributes: attrs),
                selectionRange: NSRange(location: text.utf16.count, length: 0),
                replacementRange: NSRange(location: NSNotFound, length: NSNotFound)
            )
            isComposing = true
            showCandidates(client: client)
        }
    }

    private func showCandidates(client: Any!) {
        guard let engine = engine, let label = candidateLabel, let window = candidateWindow else { return }
        let count = shurufa_candidate_count(engine)
        guard count > 0, let inputClient = client as? IMKTextInput else {
            hideCandidates()
            return
        }
        var parts: [String] = []
        for i in 0..<min(count, 9) {
            var buf = [UInt8](repeating: 0, count: 256)
            let len = shurufa_candidate_at(engine, i, &buf, buf.count)
            if len > 0 {
                parts.append("\(i + 1). \(String(decoding: buf[0..<len], as: UTF8.self))")
            }
        }
        label.stringValue = parts.joined(separator: "  ")

        var rect = NSRect(x: 0, y: 0, width: 420, height: 36)
        let firstRect = inputClient.firstRect(
            forCharacterRange: NSRange(location: 0, length: 0),
            actualRange: nil
        )
        rect.origin = NSPoint(x: firstRect.origin.x, y: firstRect.origin.y - 40)
        window.setFrame(rect, display: true)
        window.orderFront(nil)
    }

    private func hideCandidates() {
        candidateWindow?.orderOut(nil)
    }

    private func selectCandidate(_ index: Int, client: Any!) {
        guard let engine = engine else { return }
        var buf = [UInt8](repeating: 0, count: 256)
        let len = shurufa_select(engine, index, &buf, buf.count)
        if len > 0 {
            commitText(String(decoding: buf[0..<len], as: UTF8.self), client: client)
        }
        _ = shurufa_save(engine)
        updatePreedit(client: client)
    }

    override func inputText(
        _ string: String!,
        key keyCode: Int,
        modifiers flags: Int,
        client sender: Any!
    ) -> Bool {
        guard let engine = engine else { return false }

        // 控制键优先处理（在文本到达前）
        switch keyCode {
        case 51: // Backspace
            if isComposing {
                _ = shurufa_backspace(engine)
                updatePreedit(client: sender)
                return true
            }
            return false
        case 53: // Escape
            if isComposing {
                shurufa_clear(engine)
                updatePreedit(client: sender)
                return true
            }
            return false
        case 125, 126: // 下 / 上箭头翻页
            if isComposing {
                _ = shurufa_flip_page(engine, keyCode == 125 ? 1 : -1)
                showCandidates(client: sender)
                return true
            }
            return false
        default:
            break
        }

        guard let text = string, !text.isEmpty else { return false }

        if isComposing {
            if keyCode == 36 || keyCode == 49 { // Return / Space 选首候选
                selectCandidate(0, client: sender)
                return true
            }
            if text.count == 1, let digit = Int(text), (1...9).contains(digit) {
                selectCandidate(digit - 1, client: sender)
                return true
            }
        }

        for scalar in text.unicodeScalars {
            // 仅将 ASCII 字符交给拼音引擎；其他字符直接上屏
            if scalar.value > 0x7F {
                commitText(String(scalar), client: sender)
                continue
            }
            var buf = [UInt8](repeating: 0, count: 512)
            let state = shurufa_feed(engine, scalar.value, &buf, buf.count)
            if state == 1 {
                let len = strlen_utf8(buf)
                commitText(String(decoding: buf[0..<len], as: UTF8.self), client: sender)
            }
        }
        updatePreedit(client: sender)
        return true
    }

    private func strlen_utf8(_ buf: [UInt8]) -> Int {
        if let zero = buf.firstIndex(of: 0) {
            return zero
        }
        return buf.count
    }

    override func deactivateServer(_ sender: Any!) {
        if let engine = engine {
            let raw = commitBufferRaw(engine)
            if !raw.isEmpty {
                commitText(raw, client: sender)
            }
            _ = shurufa_save(engine)
        }
        super.deactivateServer(sender)
    }

    private func commitBufferRaw(_ engine: UnsafeMutableRawPointer) -> String {
        var buf = [UInt8](repeating: 0, count: 256)
        let len = shurufa_commit_raw(engine, &buf, buf.count)
        return len > 0 ? String(decoding: buf[0..<len], as: UTF8.self) : ""
    }
}
