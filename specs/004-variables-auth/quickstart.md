# Quickstart: Variables System & Core Authentication

**Feature**: `004-variables-auth`

A validation guide proving the feature works end-to-end. References detailed definitions in [`data-model.md`](./data-model.md) and contracts in [`contracts/`](./contracts/) rather than duplicating them.

## Prerequisites

- Zed with the `zed-rest-client` extension loaded (build: `cargo build --target wasm32-wasip1`).
- The `.http`/`.rest` testing target from previous features (native engine, no CLI).
- A workspace root with: an optional `environments.json`, an optional `.env`, and the `.http` files under test.
- Rust toolchain + `cargo test` for the unit-test validation path.

## Build & Load

```bash
cargo build --target wasm32-wasip1 --release
# Load the extension in Zed; open a .http file in the workspace.
/check-tools   # confirm native mode is active
```

## Test Suite (validation before manual run)

```bash
cargo test --lib        # existing 32 tests (regression) + new variables/* suite
cargo test --tests      # integration + contract
```

Expected: all tests green, including: resolver precedence & cycle detection, all six generators, env JSON parsing + switch, `.env` parsing, `@name = response.body.path` extraction, Basic/Bearer header construction, `@auth` parsing, redaction, and blocked-execution cases. Coverage on the `src/variables/` module ≥90% (SC-008).

## Manual Scenarios

### 1. Environments file + switching (US1)

Create `environments.json`:
```json
{ "dev": { "base_url": "http://localhost:3000" }, "prod": { "base_url": "https://api.example.com" } }
```
Create `case.http`:
```http
### Users
GET {{base_url}}/users HTTP/1.1
```
- Run `Set Environment` → pick `dev` (status bar shows `dev`), then `Send Request`.
- **Expected**: request goes to `http://localhost:3000/users`; switching to `prod` changes subsequent sends to `https://api.example.com/users` with no restart (US1 AS1/AS2, SC-002).

### 2. Placeholders in URL, header, body (US2)

```http
### Placeholders
GET {{base_url}}/users HTTP/1.1
X-Tenant: {{tenant}}
Content-Type: application/json

{"request_id": "{{request_id}}"}
```
- **Expected**: all three locations interpolated from the active env (US2 AS1/AS2, FR-004).

### 3. Undefined variable blocks execution (US2, FR-005)

Replace one placeholder with `{{undefined_var}}` and send.
- **Expected**: request is **not** dispatched; panel shows a clear error naming `undefined_var`; the resolution report lists the failed entry (SC-003). No squiggle appears in the buffer (see deviation note in contracts — diagnostics unavailable in the 0.1.0 host API).

### 4. Nested values + cycle (US2 AS3)

Declare `a={{b}}` and `b={{a}}` in the active environment.
- **Expected**: resolving `{{a}}` visits a → b → a (cycle); a `Circular variable reference` error, never a hang.

### 5. Dynamic variables (US3)

```http
### Dynamics
GET {{base_url}}/audit HTTP/1.1
X-Request-Id: {{$guid}}
X-At: {{$timestamp}}
X-Date: {{$datetime "dd/MM/yyyy"}}
X-N: {{$randomInt 1 100}}
X-Env: {{$processEnv PATH}}
X-Dot: {{$dotenv SECRET_TOKEN}}
```
- **Expected**: `X-Request-Id` valid UUIDv4 (and different on re-run); `X-At` ≈ now (±5s); `X-Date` dd/MM/yyyy; `X-N` in `[1,100]`; `X-Env` equals `$PATH`; `X-Dot` equals `SECRET_TOKEN` in a root `.env` file (FR-006, US3 AS1-6).

### 6. `$randomInt` arg errors (edge case)

`{{$randomInt}}` with no bounds.
- **Expected**: clear usage error (not 500/panic).

### 7. Response variables chaining (US4)

```http
### Login
POST https://example.com/login HTTP/1.1
Content-Type: application/json

{}
@token = response.body.token

### Profile
GET https://example.com/profile HTTP/1.1
Authorization: Bearer {{token}}
```
- Run `Login` first, then `Profile`.
- **Expected**: `Authorization` is `Bearer <token-from-body>` (US4 AS1, FR-007).
- Run `Profile` before `Login` → **Expected**: blocked with "variable not yet available" style error (AS4).

### 8. Missing path extraction (US4 AS2)

`@bad = response.body.missing.deep` against a body without that path.
- **Expected**: `Not a valid JSON value at path "missing.deep"`.

### 9. Basic auth (US5)

```http
### Secured
GET {{base_url}}/secure HTTP/1.1
Authorization: Basic {{username}}:{{password}}
```
with `username=admin`, `password=s3cret` in env.
- **Expected**: header equals `Basic YWRtaW46czNjcmV0` (US5 AS1, SC-006).

### 10. `@auth` directive (US5 AS2/AS3)

```http
### Using @auth
@auth basic {{username}} {{password}}
GET {{base_url}}/secure HTTP/1.1
```
- **Expected**: equivalent `Authorization: Basic ...` header; `@auth bearer {{token}}` → `Authorization: Bearer <token>`.

### 11. Redaction in logs (FR-009, SC-007)

Trigger debug logging during scenario 1.
- **Expected**: environment values appear only as `{{base_url}} => "***"` — never raw.

### 12. Clear variables (US4 AS3)

After scenario 7, run `Clear Variables`. Re-run `Profile`.
- **Expected**: `{{token}}` is undefined (blocked) — store was cleared.

### 13. Missing/malformed env file

Delete `environments.json` → requests still run using only dynamic/process scopes (FR-003). Write invalid JSON → **Expected**: clear `Invalid environment file` error at dispatch; no crash.

## Definition of Done

- [ ] Scenarios 1, 2, 3, 4, 5, 6 pass (US1–4 core, security edges).
- [ ] Scenarios 7, 8, 9, 10 pass (US4–5, auth).
- [ ] Scenarios 11, 12, 13 pass (guard rails).
- [ ] `cargo test` green with `src/variables/` coverage ≥90% (SC-008).
- [ ] No CLI, no new crate, no raw credential logged (SC-007).
