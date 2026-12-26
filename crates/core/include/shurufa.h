#ifndef SHURUFA_H
#define SHURUFA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* 输入法核心 C ABI。所有输出字符串为 UTF-8，写入调用方缓冲区并返回字节数（不含结尾 NUL）。 */

void *shurufa_engine_new(const char *data_dir);
void shurufa_engine_free(void *engine);
int32_t shurufa_feed(void *engine, uint32_t codepoint, uint8_t *out, size_t cap);
size_t shurufa_feed_str(void *engine, const char *text, uint8_t *out, size_t cap);
size_t shurufa_backspace(void *engine);
void shurufa_clear(void *engine);
size_t shurufa_buffer(void *engine, uint8_t *out, size_t cap);
size_t shurufa_candidate_count(void *engine);
size_t shurufa_candidate_at(void *engine, size_t index, uint8_t *out, size_t cap);
size_t shurufa_select(void *engine, size_t index, uint8_t *out, size_t cap);
size_t shurufa_commit_raw(void *engine, uint8_t *out, size_t cap);
size_t shurufa_flip_page(void *engine, int32_t delta);
bool shurufa_add_word(void *engine, const char *word, const char *pinyin);
bool shurufa_save(void *engine);
void shurufa_set_fuzzy(void *engine, bool enabled);
const char *shurufa_version(void);

#ifdef __cplusplus
}
#endif

#endif
