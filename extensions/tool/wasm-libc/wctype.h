/* Declarations of the C library subset tree-sitter's wasm loader gives a grammar
 * (tree-sitter/lib/src/wasm-stdlib/imports.txt). Declarations only: the loader
 * links the definitions when it loads the grammar. */
#pragma once
#include <stdint.h>
typedef uint32_t wint_t;
int iswalnum(wint_t c);
int iswalpha(wint_t c);
int iswblank(wint_t c);
int iswdigit(wint_t c);
int iswlower(wint_t c);
int iswpunct(wint_t c);
int iswspace(wint_t c);
int iswupper(wint_t c);
int iswxdigit(wint_t c);
wint_t towlower(wint_t c);
wint_t towupper(wint_t c);
