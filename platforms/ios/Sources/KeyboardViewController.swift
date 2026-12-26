import UIKit

/// iOS 自定义键盘扩展宿主。
/// 注意：iOS 不允许第三方安装系统级输入法，本扩展需在「设置 → 键盘 → 键盘」中启用后手动切换。
final class KeyboardViewController: UIInputViewController {
    private var engine: UnsafeMutableRawPointer?
    private var preeditLabel: UILabel!
    private var candidateStack: UIStackView!

    override func viewDidLoad() {
        super.viewDidLoad()
        engine = shurufa_engine_new(nil)
        setupUI()
    }

    deinit {
        if let engine = engine {
            shurufa_engine_free(engine)
        }
    }

    private func setupUI() {
        let stack = UIStackView()
        stack.axis = .vertical
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            stack.topAnchor.constraint(equalTo: view.topAnchor),
            stack.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])

        preeditLabel = UILabel()
        preeditLabel.textAlignment = .center
        preeditLabel.textColor = .secondaryLabel
        preeditLabel.heightAnchor.constraint(equalToConstant: 28).isActive = true
        stack.addArrangedSubview(preeditLabel)

        candidateStack = UIStackView()
        candidateStack.axis = .horizontal
        candidateStack.distribution = .equalSpacing
        candidateStack.alignment = .center
        candidateStack.heightAnchor.constraint(equalToConstant: 40).isActive = true
        candidateStack.backgroundColor = .secondarySystemBackground
        stack.addArrangedSubview(candidateStack)

        for row in ["qwertyuiop", "asdfghjkl", "zxcvbnm"] {
            let line = UIStackView()
            line.axis = .horizontal
            line.distribution = .fillEqually
            line.spacing = 2
            for ch in row {
                line.addArrangedSubview(keyButton(String(ch)) { [weak self] in
                    self?.onKey(ch)
                })
            }
            stack.addArrangedSubview(line)
        }

        let bottom = UIStackView()
        bottom.axis = .horizontal
        bottom.distribution = .fillEqually
        bottom.spacing = 2
        bottom.addArrangedSubview(keyButton("空格") { [weak self] in self?.onSpace() })
        bottom.addArrangedSubview(keyButton("⌫") { [weak self] in self?.onBackspace() })
        bottom.addArrangedSubview(keyButton("换行") { [weak self] in
            self?.textDocumentProxy.insertText("\n")
        })
        stack.addArrangedSubview(bottom)
        refresh()
    }

    private func keyButton(_ title: String, handler: @escaping () -> Void) -> UIButton {
        let button = UIButton(type: .system)
        button.setTitle(title, for: .normal)
        button.titleLabel?.font = .systemFont(ofSize: 18)
        button.backgroundColor = .tertiarySystemBackground
        button.layer.cornerRadius = 6
        button.heightAnchor.constraint(equalToConstant: 42).isActive = true
        button.tag = 1
        button.accessibilityIdentifier = "shurufa_key"
        button.addAction(UIAction { _ in handler() }, for: .touchUpInside)
        return button
    }

    private func bufferText() -> String {
        guard let engine = engine else { return "" }
        var buf = [UInt8](repeating: 0, count: 256)
        let n = shurufa_buffer(engine, &buf, buf.count)
        return n > 0 ? String(decoding: buf[0..<n], as: UTF8.self) : ""
    }

    private func onKey(_ ch: Character) {
        guard let engine = engine else { return }
        for scalar in String(ch).unicodeScalars {
            var buf = [UInt8](repeating: 0, count: 512)
            let state = shurufa_feed(engine, scalar.value, &buf, buf.count)
            if state == 1 {
                let len = buf.firstIndex(of: 0) ?? buf.count
                textDocumentProxy.insertText(String(decoding: buf[0..<len], as: UTF8.self))
            }
        }
        refresh()
    }

    private func onSpace() {
        guard let engine = engine else { return }
        if shurufa_candidate_count(engine) > 0 {
            var buf = [UInt8](repeating: 0, count: 256)
            let n = shurufa_select(engine, 0, &buf, buf.count)
            if n > 0 {
                textDocumentProxy.insertText(String(decoding: buf[0..<n], as: UTF8.self))
            }
            _ = shurufa_save(engine)
        } else {
            textDocumentProxy.insertText(" ")
        }
        refresh()
    }

    private func onBackspace() {
        guard let engine = engine else { return }
        if !bufferText().isEmpty {
            _ = shurufa_backspace(engine)
            refresh()
        } else {
            textDocumentProxy.deleteBackward()
        }
    }

    private func refresh() {
        preeditLabel.text = bufferText()
        candidateStack.arrangedSubviews.forEach { $0.removeFromSuperview() }
        guard let engine = engine else { return }
        let count = min(shurufa_candidate_count(engine), 8)
        for i in 0..<count {
            var buf = [UInt8](repeating: 0, count: 256)
            let n = shurufa_candidate_at(engine, i, &buf, buf.count)
            let word = String(decoding: buf[0..<n], as: UTF8.self)
            let item = UIButton(type: .system)
            item.setTitle(word, for: .normal)
            item.tag = i
            item.addAction(UIAction { [weak self] _ in self?.pick(i) }, for: .touchUpInside)
            candidateStack.addArrangedSubview(item)
        }
    }

    private func pick(_ index: Int) {
        guard let engine = engine else { return }
        var buf = [UInt8](repeating: 0, count: 256)
        let n = shurufa_select(engine, index, &buf, buf.count)
        if n > 0 {
            textDocumentProxy.insertText(String(decoding: buf[0..<n], as: UTF8.self))
        }
        _ = shurufa_save(engine)
        refresh()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        if let engine = engine {
            _ = shurufa_save(engine)
        }
    }
}
