# zed-rest-client — suggested commands

- Test (all targets): `cargo test --all-targets`
- Coverage with threshold: `cargo llvm-cov --all-targets --fail-under-lines 90`
- Coverage JSON export (for drill-down): `cargo llvm-cov --all-targets --json --output-path /tmp/cov.json`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Format check: `cargo fmt --all -- --check`
- Format apply: `cargo fmt`
- Build WASM (extension packaging): check scripts/ dir; normal `cargo build` also works for rlib target.
- Never use nightly/`cargo +nightly` — not installed. Use stable only.

## Darwin notes
- Default shell zsh. Temporary working dir for ad-hoc files: /var/folders/5_/pjy016857rz8rsf1sll59d040000gn/T/opencode.
- No special util differences.