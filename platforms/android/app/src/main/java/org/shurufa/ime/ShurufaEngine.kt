package org.shurufa.ime

/** 通过 JNI 调用 Rust 核心引擎，所有数据保存在应用私有目录，不联网。 */
class ShurufaEngine(dataDir: String) {
    companion object {
        init {
            System.loadLibrary("shurufa_jni")
        }
    }

    private val handle: Long = nativeNew(dataDir)

    fun feed(codepoint: Int): String? = nativeFeed(handle, codepoint)
    fun buffer(): String = nativeBuffer(handle)
    fun candidates(): List<String> = nativeCandidates(handle)
    fun select(index: Int): String = nativeSelect(handle, index)
    fun backspace() = nativeBackspace(handle)
    fun clear() = nativeClear(handle)
    fun commitRaw(): String = nativeCommitRaw(handle)
    fun flipPage(delta: Int): List<String> = nativeFlipPage(handle, delta)
    fun save() = nativeSave(handle)

    protected fun finalize() {
        if (handle != 0L) nativeFree(handle)
    }

    private external fun nativeNew(dataDir: String): Long
    private external fun nativeFree(handle: Long)
    private external fun nativeFeed(handle: Long, codepoint: Int): String?
    private external fun nativeBuffer(handle: Long): String
    private external fun nativeCandidates(handle: Long): Array<String>
    private external fun nativeSelect(handle: Long, index: Int): String
    private external fun nativeBackspace(handle: Long)
    private external fun nativeClear(handle: Long)
    private external fun nativeCommitRaw(handle: Long): String
    private external fun nativeFlipPage(handle: Long, delta: Int): Array<String>
    private external fun nativeSave(handle: Long): Boolean
}
