#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "shurufa.h"

static char *jstring_to_c(JNIEnv *env, jstring s) {
    if (s == NULL) return NULL;
    const char *chars = (*env)->GetStringUTFChars(env, s, NULL);
    if (chars == NULL) return NULL;
    char *copy = strdup(chars);
    (*env)->ReleaseStringUTFChars(env, s, chars);
    return copy;
}

static jstring bytes_to_jstring(JNIEnv *env, const uint8_t *buf, size_t len) {
    char *tmp = (char *)malloc(len + 1);
    if (tmp == NULL) return NULL;
    memcpy(tmp, buf, len);
    tmp[len] = '\0';
    jstring result = (*env)->NewStringUTF(env, tmp);
    free(tmp);
    return result;
}

JNIEXPORT jlong JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeNew(JNIEnv *env, jclass cls, jstring data_dir) {
    (void)cls;
    char *dir = jstring_to_c(env, data_dir);
    void *engine = shurufa_engine_new(dir);
    free(dir);
    return (jlong)(intptr_t)engine;
}

JNIEXPORT void JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeFree(JNIEnv *env, jclass cls, jlong handle) {
    (void)env;
    (void)cls;
    shurufa_engine_free((void *)(intptr_t)handle);
}

JNIEXPORT jstring JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeFeed(JNIEnv *env, jclass cls, jlong handle, jint codepoint) {
    (void)cls;
    uint8_t buf[512];
    int32_t state = shurufa_feed((void *)(intptr_t)handle, (uint32_t)codepoint, buf, sizeof(buf));
    if (state != 1) return NULL;
    return bytes_to_jstring(env, buf, strlen((const char *)buf));
}

JNIEXPORT jstring JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeBuffer(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    uint8_t buf[256];
    size_t n = shurufa_buffer((void *)(intptr_t)handle, buf, sizeof(buf));
    return bytes_to_jstring(env, buf, n);
}

static jobjectArray candidate_array(JNIEnv *env, jlong handle) {
    void *engine = (void *)(intptr_t)handle;
    size_t count = shurufa_candidate_count(engine);
    jclass string_cls = (*env)->FindClass(env, "java/lang/String");
    jobjectArray arr = (*env)->NewObjectArray(env, (jsize)count, string_cls, NULL);
    for (size_t i = 0; i < count; ++i) {
        uint8_t buf[512];
        size_t n = shurufa_candidate_at(engine, i, buf, sizeof(buf));
        (*env)->SetObjectArrayElement(env, arr, (jsize)i, bytes_to_jstring(env, buf, n));
    }
    return arr;
}

JNIEXPORT jobjectArray JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeCandidates(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    return candidate_array(env, handle);
}

JNIEXPORT jobjectArray JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeFlipPage(JNIEnv *env, jclass cls, jlong handle, jint delta) {
    (void)cls;
    shurufa_flip_page((void *)(intptr_t)handle, (int32_t)delta);
    return candidate_array(env, handle);
}

JNIEXPORT jstring JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeSelect(JNIEnv *env, jclass cls, jlong handle, jint index) {
    (void)cls;
    uint8_t buf[512];
    size_t n = shurufa_select((void *)(intptr_t)handle, (size_t)index, buf, sizeof(buf));
    return bytes_to_jstring(env, buf, n);
}

JNIEXPORT void JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeBackspace(JNIEnv *env, jclass cls, jlong handle) {
    (void)env;
    (void)cls;
    shurufa_backspace((void *)(intptr_t)handle);
}

JNIEXPORT void JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeClear(JNIEnv *env, jclass cls, jlong handle) {
    (void)env;
    (void)cls;
    shurufa_clear((void *)(intptr_t)handle);
}

JNIEXPORT jstring JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeCommitRaw(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    uint8_t buf[512];
    size_t n = shurufa_commit_raw((void *)(intptr_t)handle, buf, sizeof(buf));
    return bytes_to_jstring(env, buf, n);
}

JNIEXPORT jboolean JNICALL
Java_org_shurufa_ime_ShurufaEngine_nativeSave(JNIEnv *env, jclass cls, jlong handle) {
    (void)env;
    (void)cls;
    return shurufa_save((void *)(intptr_t)handle) ? JNI_TRUE : JNI_FALSE;
}
