/* Declarations of the C library subset tree-sitter's wasm loader gives a grammar
 * (tree-sitter/lib/src/wasm-stdlib/imports.txt). Declarations only: the loader
 * links the definitions when it loads the grammar. */
#pragma once
#include <stddef.h>
/* Nothing of stdio is given to a grammar; this header lets a scanner include it. */
