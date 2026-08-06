# Usage Guide

Detailed instructions for each feature of the zed-rest-client extension.

## Syntax Highlighting

Opening any `.http` or `.rest` file automatically applies syntax highlighting:

- **Method keywords** (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS) — styled as `function.method`
- **URLs** — styled as `string.special.url`
- **Header names** — styled as `property`
- **Header values** — styled as `string`
- **Comments** (lines starting with `#`) — styled as `comment`
- **Request separators** (`###`) — styled as `comment.documentation`
- **JSON bodies** — injected syntax highlighting (full JSON grammar)
- **XML bodies** — injected syntax highlighting (full XML grammar)
- **GraphQL bodies** — injected syntax highlighting (full GraphQL grammar)

Bracket matching works for `{}`, `[]`, `()`, and `<>`.

## Multi-Request Files

Use `###` to separate request blocks within a single file:

```http
### Get User
GET https://api.example.com/users/1 HTTP/1.1
Authorization: Bearer {{token}}

### Create User
POST https://api.example.com/users HTTP/1.1
Content-Type: application/json

{
  "name": "Alice",
  "email": "alice@example.com"
}

### Update User
PUT https://api.example.com/users/1 HTTP/1.1
Content-Type: application/json

{
  "name": "Alice Updated"
}
```

Each request block receives a stable `file_number` starting from 0.

### Cursor-Aware Execution

- **Cursor inside a request block** → executes that request
- **Cursor between blocks on `###`** → executes the following request
- **Cursor before first request** → executes the first request
- **Empty file** → displays "No requests found in file."

## Autocompletion

The extension integrates with `kulala-ls` for HTTP-aware completions.

### Installation

```bash
npm install -g @mistweaverco/kulala-ls
```

### What completions are provided

- **HTTP Methods**: GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS
- **Header names**: Content-Type, Authorization, Accept, etc.
- **Header values**: Common MIME types
- **HTTP Versions**: HTTP/1.1, HTTP/2
- **URL schemes**: http://, https://

### Graceful Degradation

If `kulala-ls` is not installed, the extension still works:
- No LSP error messages appear
- Zeds built-in word completion still works
- Syntax highlighting, formatting, and execution are unaffected

## Formatting

Format `.http` and `.rest` files on save using `kulala-fmt`.

### Setup

1. Install `kulala-fmt`:
   ```bash
   npm install -g @mistweaverco/kulala-fmt
   ```

2. Add to Zed `settings.json`:
   ```json
   {
     "languages": {
       "HTTP": {
         "formatter": {
           "external": {
             "command": "kulala-fmt-stdin",
             "arguments": []
           }
         },
         "format_on_save": "on"
       }
     }
   }
   ```

The `kulala-fmt-stdin` script is bundled with the extension (in `scripts/`). It bridges `kulala-fmt` (file-path-only tool) to Zeds stdin/stdout formatter model by writing stdin to a temp file, running `kulala-fmt format` on it, and outputting the result to stdout.

### Without `kulala-fmt`

If `kulala-fmt` is not installed, formatting is simply unavailable — no errors or warnings appear. Install it when you want automatic formatting.

## Checking Tool Availability

Run `Zed Rest Client: Check Tools` to verify which tools are available:

- ✅ `httpyac` found — request execution is available
- ❌ `httpyac` not found — request execution will fail with a "tool not installed" message
- ✅ `kulala-ls` found — autocompletion is available
- ❌ `kulala-ls` not found — only word completion is available
- ✅ `kulala-fmt` found — formatting is available
- ❌ `kulala-fmt` not found — formatting is unavailable

## Executing Requests

### Send Request Command

1. Open a `.http` or `.rest` file
2. Place your cursor on or near the request you want to send
3. Run `Zed REST Client: Send Request` (from the command palette)

The extension will:
1. Parse the file into request blocks
2. Identify the request at/nearest your cursor
3. Execute it **natively** via Zed's host HTTP client (no external CLI required)
4. Render the response in the terminal panel

### Native Execution

Execution uses `zed_extension_api::http_client::fetch()`, performed on the Zed
host side. Supported methods: GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS.
Responses are automatically decompressed by the host (gzip/deflate/brotli).

A body larger than the configured cap (default 10 MB) is truncated with a
"body truncated" notice. A request still in flight when a new one is sent is
shown as its own entry; cancel is available for the in-flight request.

### CLI Fallback

To use the legacy `httpyac`-CLI path instead of the native engine, set
`"zed-rest-client": { "execution_mode": "cli" }` in your Zed settings and
install `httpyac` (`npm install -g httpyac`).

### Re-run, Cancel, Save, Panel

- **Re-run** (`Zed REST Client: Re-run`): re-sends the **last** executed request, regardless of where the cursor currently is.
- **Cancel** (`Zed REST Client: Cancel`): aborts the in-flight request and marks the session cancelled; a graceful no-op if nothing is in flight.
- **Save Response** (`Zed REST Client: Save Response`): emits the response body under a timestamped filename whose extension derives from the Content-Type (`.json`/`.xml`/`.html`/`.txt`), for writing to disk.
- **Panel** (`Zed REST Client: Panel`): prints the persistible session state (current status, last request, response status/timing, last error).

### Multi-Request Example

```http
GET https://jsonplaceholder.typicode.com/posts/1 HTTP/1.1

###

POST https://jsonplaceholder.typicode.com/posts HTTP/1.1
Content-Type: application/json

{
  "title": "My Post",
  "body": "This is the body of my post.",
  "userId": 1
}
```

Place cursor on line 1 → executes `GET /posts/1`
Place cursor on line 5 → executes `POST /posts`
Place cursor on line 3 (between `###`) → executes `POST /posts` (nearest)

## Variables & Environments

Requests can reference **variables** in the URL, header values, and body using
`{{ name }}` syntax. Variables are resolved before dispatch; a variable that
cannot be resolved **blocks** the request and prints a redacted resolution
report instead of sending it.

### Environment Files

Create an `environments.json` (or the VSCode REST Client
`http-client.env.json` convention) at your **workspace root**:

```json
{
  "dev": {
    "base_url": "http://localhost:3000",
    "api_key": "dev-secret"
  },
  "prod": {
    "base_url": "https://api.example.com"
  }
}
```

Switch the active environment with `Zed REST Client: Set Environment`
(selecting a name) or `Zed REST Client: Set Environment` with no argument to
list the available environments. The active environment name appears in
`Zed REST Client: Check Tools` and is remembered for the current session.

> The 0.1.0 host API has no persistence surface, so the active environment is
> kept in memory for the extension lifetime (documented deviation).

### `.env` Files

A `.env` file at the workspace root is always loaded:

```bash
DATABASE_URL=postgres://localhost/app
SECRET_TOKEN=s3cret
```

`.env` values are consultable after the active environment in the resolution
order. Keys are looked up with `{{ DATABASE_URL }}` or the `$dotenv` generator.

### Resolution Order

When a `{{ name }}` is encountered, the first match wins (FR-011):

1. **Response variables** — captured from previous requests in the buffer
2. **Active environment** — `environments.json` / `http-client.env.json`
3. **`.env`** — workspace-root `.env` file
4. **Process environment** — e.g. `{{ HOME }}`

### Dynamic Variables

| Variable          | Description                                              |
|-------------------|----------------------------------------------------------|
| `{{ $guid }}`     | Random UUID v4                                           |
| `{{ $timestamp }}`| Current Unix epoch seconds                                |
| `{{ $datetime }}` | Current UTC time, ISO-8601 by default                     |
| `{{ $datetime "dd/MM/yyyy" }}` | Formatted UTC time (strftime)               |
| `{{ $randomInt 1 100 }}` | Inclusive random integer within `[min, max]`     |
| `{{ $processEnv PATH }}` | Value of a process environment variable           |
| `{{ $dotenv SECRET_TOKEN }}` | Value of a workspace `.env` key             |

### Capturing Response Values

Bind a value from a JSON response to a variable with an `@name` declaration,
then reference it in later requests in the same buffer:

```http
@token = response.body.token
POST https://api.example.com/login HTTP/1.1
Content-Type: application/json

{ "username": "admin", "password": "s3cret" }

###

GET https://api.example.com/profile HTTP/1.1
Authorization: Bearer {{ token }}
```

Array indexes are supported: `@first_id = response.body.items[0].id`. Captures
are held in memory per buffer and discarded on `Zed REST Client: Clear
Variables`. Executing a request that references a captured variable that has
not been produced yet blocks with a clear error.

### Authentication

Use an `@auth` directive to add a header without typing it:

```http
@auth basic {{ username }} {{ password }}
GET https://api.example.com/account HTTP/1.1

###

@auth bearer {{ token }}
GET https://api.example.com/me HTTP/1.1
```

`@auth basic <user> <password>` produces `Authorization: Basic base64(user:pass)`;
`@auth bearer <token>` produces `Authorization: Bearer <token>`; `@auth none`
suppresses an inherited header. An explicit `Authorization` header on the
request takes precedence. Secrets are not echoed: only placeholders and a
redacted `***` are shown in reports and output.

> **Note on security:** never commit `environments.json`/`http-client.env.json`
> or `.env` files. Add them to `.gitignore` (`environments.json`,
> `http-client.env.json`, `.env`).

### Advanced Authentication

Four additional authentication schemes are available via `@` directives. All
credentials resolve through the variables engine first (`{{ ... }}`), and no
raw secret value is ever echoed — reports and output render redacted `***`.

#### Digest

`@auth digest` intercepts the server's `401` + `WWW-Authenticate: Digest`
challenge and re-dispatches with an RFC 7616 `Authorization: Digest` header
(`qop="auth"`, `algorithm="MD5"`). Credentials come from variables:

```http
@auth digest
GET https://httpbin.org/digest-auth/{{ username }}/{{ password }} HTTP/1.1
```

A fresh `cnonce` and a monotonic `nc` counter are generated per challenge.
Unsupported challenges (e.g. `SHA-256`) block with a clear error instead of
sending a malformed header.

#### SSL Client Certificates

Mutual TLS identities are declared with `@cert <path>` and an optional
`@cert-pass <variable>`:

```http
@cert ./certs/client.pfx
@cert-pass {{ cert_pass }}
GET https://api.example.com/secure HTTP/1.1
```

PKCS#12 (`.pfx`/`.p12`) and PEM certificate+key files are loaded and validated
up front (wrong passphrase, missing private key, or a key that does not match
the certificate fail fast). The identity is carried on a dormant engine seam
until the host HTTP API exposes client-TLS configuration.

#### AWS Signature V4

`@aws-sign-v4 <region> <service> [profile]` signs the request per AWS SigV4
(`s3`, `execute-api`, `dynamodb`):

```http
@aws-sign-v4 us-east-1 s3 my-profile
PUT https://my-bucket.s3.amazonaws.com/key.txt HTTP/1.1

hello from zed-rest-client
```

Credentials resolve **inline** (`aws-access-key-id`/`aws-secret-access-key`/
`aws-session-token` header values), then `AWS_*` process environment, then
`~/.aws/credentials` (honoring `AWS_PROFILE`). `x-amz-date`,
`Authorization`, `x-amz-content-sha256` (s3), and `x-amz-security-token`
(when a session token is present) are emitted.

#### Azure AD Client Credentials

`@azure-ad <tenant> <client_id> <client_secret> [scope]` exchanges the
credentials at `login.microsoftonline.com/{tenant}/oauth2/v2.0/token` and
injects `Authorization: Bearer <access_token>`:

```http
@azure-ad {{ tenant }} {{ client_id }} {{ client_secret }}
GET https://graph.microsoft.com/v1.0/me HTTP/1.1
```

Tokens are cached in memory for the extension session keyed by
`(tenant, client_id)` and refreshed on expiry (conservative 300s default).
Failed token requests surface the server's `error_description` — never the
`client_secret`.

## Keyboard Shortcuts

No default keyboard shortcuts are set. Bind them in your `keymap.json`:

```json
[
  {
    "context": "Editor && language == 'HTTP'",
    "bindings": {
      "cmd-enter": "zed-rest-client.send-request",
      "cmd-shift-enter": "zed-rest-client.re-run",
      "ctrl-shift-c": "zed-rest-client.cancel-request",
      "ctrl-shift-p": "zed-rest-client.panel"
    }
  }
]
```

## Troubleshooting

### No syntax highlighting on `.http` files

- Restart Zed after first installing the extension
- Verify the file extension is `.http` or `.rest`
- Check that the grammar compiled successfully in Zeds language logs

### No completions appearing

- Verify `kulala-ls` is installed: `kulala-ls --help`
- Run `Zed Rest Client: Check Tools` to confirm it is discoverable
- Check that Node.js (required by `kulala-ls`) is installed

### Formatting does nothing

- Verify `kulala-fmt` is installed: `kulala-fmt --help`
- Verify `kulala-fmt-stdin` script is executable (`chmod +x scripts/kulala-fmt-stdin`)
- Check Zed settings has `format_on_save: "on"` for HTTP language

### "Tool not installed" on Send Request

- The native engine does **not** require `httpyac`. A "tool not installed" message only appears if you set `execution_mode` to `"cli"` without installing `httpyac`.
- Install `httpyac`: `npm install -g httpyac`
- Run `Zed REST Client: Check Tools` to verify discovery