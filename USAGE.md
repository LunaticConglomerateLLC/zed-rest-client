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