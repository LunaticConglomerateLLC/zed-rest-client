# zed-rest-client — task completion

When a coding task is considered done, run in order until all pass:

1. `cargo fmt --all -- --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test --all-targets`
4. `cargo llvm-cov --all-targets --fail-under-lines 90` (coverage gate; PR-only in CI but enforced locally)

Fix any failures before declaring completion. Do not amend commits; create new commits if needed (only if user asked to commit).