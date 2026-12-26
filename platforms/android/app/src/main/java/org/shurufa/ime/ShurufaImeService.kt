package org.shurufa.ime

import android.inputmethodservice.InputMethodService
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.io.File

/** Android 输入法宿主：自带 QWERTY 键盘与候选栏，调用 Rust 核心完成拼音转换。 */
class ShurufaImeService : InputMethodService() {
    private lateinit var engine: ShurufaEngine
    private lateinit var preeditView: TextView
    private lateinit var candidateRow: LinearLayout
    private var composing = false

    override fun onCreate() {
        super.onCreate()
        val dir = File(filesDir, "shurufa").apply { mkdirs() }
        engine = ShurufaEngine(dir.absolutePath)
    }

    override fun onCreateInputView(): View {
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

        preeditView = TextView(this).apply {
            gravity = Gravity.CENTER
            setPadding(16, 8, 16, 4)
            textSize = 16f
        }
        candidateRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            setPadding(8, 4, 8, 10)
            setBackgroundColor(0xFFF5F5F7.toInt())
        }
        root.addView(preeditView, LinearLayout.LayoutParams(-1, -2))
        root.addView(candidateRow, LinearLayout.LayoutParams(-1, -2))

        val rows = listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
        for (row in rows) {
            val line = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER
            }
            for (ch in row) {
                line.addView(keyButton(ch.uppercaseChar().toString()) {
                    onKey(ch)
                })
            }
            root.addView(line, LinearLayout.LayoutParams(-1, -2))
        }

        val actions = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        actions.addView(keyButton("⇧") { currentInputConnection?.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_SHIFT_LEFT)) })
        actions.addView(keyButton("123") { currentInputConnection?.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_NUM)) })
        actions.addView(keyButton("空格") { onSpace() })
        actions.addView(keyButton("⌫") { onBackspace() })
        actions.addView(keyButton("↵") { currentInputConnection?.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER)) })
        root.addView(actions, LinearLayout.LayoutParams(-1, -2))

        refresh()
        return root
    }

    private fun keyButton(label: String, onClick: () -> Unit): Button =
        Button(this).apply {
            text = label
            textSize = 16f
            layoutParams = LinearLayout.LayoutParams(0, 120, 1f).apply { setMargins(2, 2, 2, 2) }
            setOnClickListener { onClick() }
        }

    private fun onKey(ch: Char) {
        val committed = engine.feed(ch.code)
        if (committed != null) {
            currentInputConnection?.commitText(committed, 1)
            composing = false
        } else {
            composing = true
        }
        refresh()
    }

    private fun onSpace() {
        if (composing) {
            val text = engine.select(0)
            if (text != null) {
                currentInputConnection?.commitText(text, 1)
                engine.save()
            }
            composing = engine.buffer().isNotEmpty()
        } else {
            currentInputConnection?.commitText(" ", 1)
        }
        refresh()
    }

    private fun onBackspace() {
        if (composing) {
            engine.backspace()
            composing = engine.buffer().isNotEmpty()
        } else {
            currentInputConnection?.sendKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DEL))
        }
        refresh()
    }

    private fun refresh() {
        if (!::preeditView.isInitialized || !::candidateRow.isInitialized) return
        preeditView.text = engine.buffer()
        candidateRow.removeAllViews()
        for ((i, word) in engine.candidates().take(9).withIndex()) {
            val item = TextView(this).apply {
                text = "${i + 1}. $word"
                textSize = 17f
                setPadding(12, 4, 12, 4)
                setOnClickListener {
                    val picked = engine.select(i)
                    if (picked != null) {
                        currentInputConnection?.commitText(picked, 1)
                        engine.save()
                        composing = false
                        refresh()
                    }
                }
            }
            candidateRow.addView(item, LinearLayout.LayoutParams(-2, -2))
        }
    }

    override fun onDestroy() {
        engine.save()
        super.onDestroy()
    }
}
