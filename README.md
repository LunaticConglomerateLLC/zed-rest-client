# zed-rest-client

A Zed extension that provides rich HTTP client support for `.http` and `.rest` files. Edit and execute HTTP requests directly in Zed with syntax highlighting, multi-request management, autocompletion, and automatic formatting.

## Features

- **Syntax highlighting** — Methods, URLs, headers, JSON/XML/GraphQL bodies with Tree-sitter grammar
- **Multi-request files** — Parse `###`-separated request blocks with stable `file_number` indexing
- **Native HTTP execution** — Execute GET/POST/PUT/DELETE/PATCH/HEAD/OPTIONS via the Zed-host HTTP client (no external CLI required)
- **Response panel** — Color-coded status, headers, timing, and syntax-highlighted body in the terminal panel
- **Autocompletion** — HTTP methods, headers, MIME types via `kulala-ls` LSP integration
- **Formatting** — Format `.http`/`.rest` files on save with `kulala-fmt`

## Prerequisites

Execution requires **no CLI tools** — the native engine uses Zed's host HTTP client.

Optional tools (checked via `Zed REST Client: Check Tools`):

| Tool        | Purpose           | Install                                      |
|-------------|-------------------|----------------------------------------------|
| `kulala-ls` | Autocompletion    | `npm install -g @mistweaverco/kulala-ls`     |
| `kulala-fmt`| Formatting        | `npm install -g @mistweaverco/kulala-fmt`    |
| `httpyac`   | Legacy CLI fallback (only if you opt in) | `npm install -g httpyac` |

All tools are optional — the extension works without them.

## Quick Start

1. Install the extension in Zed
2. Create a file ending in `.http` or `.rest`:

```http
GET https://jsonplaceholder.typicode.com/posts/1 HTTP/1.1

###

POST https://jsonplaceholder.typicode.com/posts HTTP/1.1
Content-Type: application/json

{
  "title": "foo",
  "body": "bar",
  "userId": 1
}
```

3. Place cursor on any request block and run `Zed REST Client: Send Request` (from the command palette)

The response — with color-coded status, headers, response time, and highlighted body — appears in the terminal panel.

## Configuration

### Syntax Highlighting (automatic)

Works out of the box for `.http` and `.rest` files. No configuration needed.

### Autocompletion

The extension auto-discovers `kulala-ls` on your `PATH`. Installation:

```bash
npm install -g @mistweaverco/kulala-ls
```

Once installed, completions work automatically in `.http`/`.rest` files. If `kulala-ls` is not found, Zed's built-in word completion still works.

### Native vs CLI Execution

By default the extension executes requests **natively** via Zed's host HTTP client. To opt into the legacy `httpyac`-CLI execution path, set:

```json
{
  "zed-rest-client": {
    "execution_mode": "cli"
  }
}
```

### Formatting

Add to your Zed `settings.json`:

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

The `kulala-fmt-stdin` wrapper script is bundled with the extension and bridges `kulala-fmt` (which operates on file paths) to Zed's stdin/stdout formatter model.

### Multi-Request Navigation

Use `###` separators between request blocks. Each block is assigned a stable `file_number` (0-indexed). The cursor position determines which request `Send Request` executes (request at cursor, nearest, or first if before all).

## Commands

| Command                         | Description                                              |
|---------------------------------|----------------------------------------------------------|
| `Zed REST Client: Send Request` | Execute the request at/nearest the cursor natively       |
| `Zed REST Client: Re-run`       | Re-send the last executed request (ignores cursor)       |
| `Zed REST Client: Cancel`       | Cancel the in-flight request (no-op if idle)             |
| `Zed REST Client: Save Response`| Suggest a timestamped filename + emit body for saving    |
| `Zed REST Client: Panel`        | Show the persistible session state (status/response)     |
| `Zed REST Client: Check Tools`  | Verify optional kulala-ls / kulala-fmt / httpyac on PATH |

## Known Limitations

- Grammar requires a full Zed restart after first install for Tree-sitter to compile
- `kulala-fmt` wrapper script writes to a temporary file (not purely stdin/stdout)
- Response status code is best-effort (the 0.1.0 host API does not expose it; 200/OK is reported)
- The response panel is rendered in the terminal (a non-terminal webview panel is deferred pending a stable Zed view/webview API)

## License

MIT
