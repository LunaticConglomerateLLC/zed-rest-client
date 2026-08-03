# zed-rest-client — tech stack

- Rust edition 2021; build via cargo. No tokio/reqwest (WASM constraint — httpYac/kulala external CLIs used; native execution is host-mediated via zed_extension_api http_client).
- Deps: zed_extension_api 0.1.0, serde+serde_json 1.0, chrono 0.4 (serde), anyhow 1.0, thiserror 1.0.
- [lib] crate-type = ["cdylib","rlib"], name zed_rest_client, path src/lib.rs.
- cargo features: `integration_live` (live host integration tests, default off).
- Dev tooling: cargo-llvm-cov 0.8.7 (~/.cargo/bin/cargo-llvm-cov), rustfmt max_width=100, clippy -D warnings, .clippy.toml enum-variant-size-threshold=256.
- Platform: Darwin (macOS), stable-only toolchain; no nightly.
- Zed extension API 0.1.0 details (crate ~/.cargo/registry): http_client::fetch(req)->Result<HttpResponse,String>; HttpResponse{headers list<tuple<string,string>>, body list<u8>} (no status); HttpRequestBuilder build()->Result; RedirectPolicy NoFollow/FollowLimit(u32)/FollowAll; Worktree{read-text-file, root-path, which, id, shell-env}; SlashCommandOutput{text, sections: Vec<SlashCommandOutputSection{range: Range, label}>}; LspSettings::for_worktree(name, worktree)->Result<Self>{settings: Option<serde_json::Value>}; Extension trait: new(), run_slash_command(&self,...)->Result<SlashCommandOutput,String>, language_server_command.