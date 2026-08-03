# Contract: Environment & Response-Variable Store

**Feature**: `004-variables-auth`

Loading, selection, and per-file lifecycle of variable sources plus capture storage.

## Entry Point

```rust
// src/variables/environment.rs
pub struct EnvironmentManager { /* environments: HashMap<String, Environment>, active: Option<String>, dotenv_values: HashMap<String, String> */ }

impl EnvironmentManager {
    pub fn load(file_text: Option<&str>, file_source: FileSource) -> Result<Self, ExecutionError>; // InvalidEnvironmentFile on bad JSON
    pub fn lookup(&self, name: &str) -> Option<&str>;          // active env first, then .env
    pub fn set_active(&mut self, name: Option<String>) -> Result<(), ExecutionError>;
    pub fn active_name(&self) -> Option<&str>;
}
```

```rust
// src/variables/response_store.rs
pub struct ResponseVariableStore { /* stores: HashMap<String(scope-key), HashMap<String, String>>, captures: HashMap<String, Vec<CaptureDef>> */ }

impl ResponseVariableStore {
    pub fn register_captures(&mut self, file_key: &str, defs: Vec<CaptureDef>);
    pub fn capture_from_response(&mut self, file_key: &str, capture: &CaptureDef, body: &str) -> Result<(), ExecutionError>;
    pub fn lookup(&self, file_key: &str, name: &str) -> Option<&str>;   // highest precedence scope
    pub fn clear_file(&mut self, file_key: &str);
}
```

## Mapping Rules

### Environment file formats

| Source | Format | Notes |
|--------|--------|-------|
| `environments.json` / `http-client.env.json` | JSON object: `{ "dev": { "k": "v" }, ... }` | named environments; root must be an object of string maps |
| `.env` | `KEY=VALUE` lines, `#` comments, optional `"`/`'` quotes | flat; no named environments |
| neither present | – | ignored; only process env / dynamic available ("No Environment", FR-003) |

Malformed JSON → `InvalidEnvironmentFile` at dispatch (clear error; does not crash; treated as "No Environment").

### Lookup order within the environment scope

1. Active environment (`values[name]`), else
2. Workspace `.env` (`dotenv_values[name]`), else
3. Not found in this scope group → advance to process env in the resolver chain.

### `@name = response.body.path` capture (`CaptureDef`)

- Syntax: `@capture_var = response.body.field` or `...body.arr[0].field` (dotted fields, `[n]` indices).
- Parsed in `request_parser.rs` from definition lines that precede the request being declared for (ordered).
- `capture_from_response`: after a successful dispatch, parse the (already-captured) `HttpResponse.body` via `serde_json::Value` and walk segments; missing segment / non-JSON → `ExtractionFailure(path)` reported, prior captures in the file retained.

### Store lifecycle

- Per-file scope key (file URI/path); created lazily on first parse.
- Cleared on file close (`clear_file`) or `Clear Variables` slash command.
- Never persisted to disk.

## Validation

- JSON values must be strings (non-string → coerced to string; documented).
- `lookup` in the store resolves **before** any other scope per FR-011 precedence (1).
- Duplicate `@name` declarations in one file: last declaration wins for capture purposes.

## Out of Bounds

- Does **not** write or mutate the environment file on disk.
- Does **not** persist active-environment selection (in-memory per launch; see [`research.md`](../research.md) #2).
- Does **not** implement encrypted storage or git-leak protection (spec out-of-scope; `.gitignore` guidance in T8).
