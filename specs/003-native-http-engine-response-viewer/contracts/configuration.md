# Contract: Configuration Schema

**Feature**: `003-native-http-engine-response-viewer`

User-facing configuration surfaced through the extension settings. Persisted in Zed's settings (host key-value store — see [`spec.md`](../spec.md) Assumptions).

## Settings

| Key | Type | Default | Applies to |
|-----|------|---------|------------|
| `http.executionMode` | enum `"native"` / `"cli"` | `"native"` | Engine choice (FR-001 vs FR-002 fallback) |
| `http.timeoutMs` | `u64` | `30000` | Native engine timeout (FR-011) |
| `http.fallbackCli` | enum `"httpYac"` / `"kulalaCli"` | `"httpYac"` | CLI path when `executionMode = "cli"` |
| `http.followRedirects` | bool | `true` | Redirect policy (FollowLimit(5) when true) |
| `http.maxBodyBytes` | `usize` | `10_485_760` | Display cap = 10MB (body truncation guard) |
| `http.tlsVerify` | bool | `true` | Reject invalid/self-signed certs; disabling = security warning (spec edge case) |
| `http.panelKeepOpen` | bool | `true` | Whether the response panel stays open while editing (FR-014) |

## EngineConfig (native engine runtime value)

Populated from the settings above. Includes the fields consumed by [`http-engine.md`](./http-engine.md) `EngineOptions` plus `tls_verify`.

```rust
pub struct EngineConfig {
    pub timeout_ms: u64,
    pub follow_redirects: bool,
    pub tls_verify: bool,
    pub max_body_bytes: usize,
}
pub struct PanelConfig {
    pub keep_open: bool,
    pub max_body_bytes: usize,
}
```

## Validation

- `timeoutMs` must be `> 0`.
- `maxBodyBytes` must be `> 0`.
- `executionMode` must be exactly `"native"` or `"cli"`.
- Invalid or missing values fall back to defaults (never error or crash).

## Out of Bounds

- Does **not** define storage or persistence mechanics (host manages settings).
- Does **not** include auth/credentials storage (out of scope per [`spec.md`](../spec.md)).
