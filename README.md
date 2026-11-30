# argos extensions

The public index of language plugins for argos, laid out like Zed's extension index.

- `extensions/extensions.toml` is the index. It has one table per plugin, keyed by its
  id, with `path` (or `submodule`, for a plugin that lives in its own repository) and
  `version`.
- Each plugin has its own folder with an `extension.toml`.
  - A plugin with a language server is a Rust crate that uses `argos-extension-api`
    (`crates/argos-extension-api`) and is compiled to `wasm32-wasip2`.
  - A plugin may also bring Tree-sitter grammars (`[grammars.<name>]`) and their queries
    (`languages/<Name>/*.scm`).
- Every release publishes one `.tar.gz` archive per plugin and an `index.json` that lists
  each archive's URL and SHA-256. The app reads that index from
  `https://github.com/illien-dev/argos-extensions/releases/latest/download/index.json`.

## Plugins

| id | Languages | What it does |
| -- | --------- | ------------ |
| `typescript` | TypeScript, TSX, JavaScript, JSX | Runs `typescript-language-server` (installed with npm; needs Node on the PATH) for completions and errors. |
| `rust` | Rust | Runs `rust-analyzer` (the one on the PATH, or the latest release) for completions and errors. |
| `lua` | Lua | Syntax colours from the `tree-sitter-lua` grammar. No language server. |

## Adding a plugin

1. Add a folder under `extensions/` with an `extension.toml`. If the plugin has a
   language server, also add a crate and list it in `extensions/Cargo.toml`.
2. Add `[<id>] path = "<folder>"` and `version` to `extensions/extensions.toml`.
3. Open a pull request. Each one is reviewed before it is merged.

## Building locally

```
rustup target add wasm32-wasip2
powershell -NoProfile -ExecutionPolicy Bypass -File extensions\tool\package.ps1
```

Grammars also need git and a clang that has the WebAssembly target (the LLVM release
for Windows has one).

## Licence

Apache-2.0. `crates/argos-extension-api` adapts the interface of Zed's
`zed_extension_api` (Apache-2.0); see `NOTICE`. Each grammar keeps its own licence beside
its queries.
