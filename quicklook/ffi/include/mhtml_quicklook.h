#ifndef MHTML_QUICKLOOK_H
#define MHTML_QUICKLOOK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    char *html;
    char *error;
    bool uses_mermaid;
} MhtmlQuickLookResult;

MhtmlQuickLookResult mhtml_quicklook_render(
    const uint8_t *markdown_ptr,
    size_t markdown_len,
    const char *theme_name,
    const char *fallback_title,
    const char *base_url,
    const char *csp_nonce
);

void mhtml_quicklook_free_result(MhtmlQuickLookResult result);

#ifdef __cplusplus
}
#endif

#endif /* MHTML_QUICKLOOK_H */
