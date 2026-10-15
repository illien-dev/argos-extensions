/* Declarations of the C library subset tree-sitter's wasm loader gives a grammar
 * (tree-sitter/lib/src/wasm-stdlib/imports.txt). Declarations only: the loader
 * links the definitions when it loads the grammar. */
#pragma once
#include <stddef.h>
void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *ptr, size_t size);
void free(void *ptr);
