# zed-rest-client

A Zed extension that provides rich HTTP client support for `.http` and `.rest` files. Edit and execute HTTP requests directly in Zed with syntax highlighting, multi-request management, autocompletion, and automatic formatting.

## Features

- **Syntax highlighting** — Methods, URLs, headers, JSON/XML/GraphQL bodies with Tree-sitter grammar
- **Multi-request files** — Parse `###`-separated request blocks with stable `file_number` indexing
- **Cursor-aware execution** — Send the request at or nearest your cursor position
- **Autocompletion** — HTTP methods, headers, MIME types via `kulala-ls` LSP integration
- **Formatting** — Format `.http`/`.rest` files on save with `kulala-fmt`

### Coming Soon (Phase 3+)

- Response display in Zeds terminal panel
- Variable interpolation (environment files, per-request variables)
- Response history with execution timing
- Request chaining with response extraction

## Prerequisites

Required tools (checked via `Zed Rest Client: Check Tools`):

| Tool        | Purpose           | Install                                      |
|-------------|-------------------|----------------------------------------------|
| `httpyac`   | Request execution | `npm install -g httpyac`                     |
| `kulala-ls` | Autocompletion    | `npm install -g @mistweaverco/kulala-ls`     |
| `kulala-fmt`| Formatting        | `npm install -g @mistweaverco/kulala-fmt`    |

All tools are optional — the extension works without them but with reduced functionality.

## Quick Start

1. Install the extension in Zed
2. (Optional) Install prerequisites above
3. Create a file ending in `.http` or `.rest`:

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

4. Place cursor on any request block and run `Zed Rest Client: Send Request`

## Configuration

### Syntax Highlighting (automatic)

Works out of the box for `.http` and `.rest` files. No configuration needed.

### Autocompletion

The extension auto-discovers `kulala-ls` on your `PATH`. Installation:

```bash
npm install -g @mistweaverco/kulala-ls
```

Once installed, completions work automatically in `.http`/`.rest` files.

If `kulala-ls` is not found, Zeds built-in word completion still works — the extension does not crash or error.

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

The `kulala-fmt-stdin` wrapper script is bundled with the extension and bridges `kulala-fmt` (which operates on file paths) to Zeds stdin/stdout formatter model.

```bash
# Install the formatter
npm install -g @mistweaverco/kulala-fmt
```

### Multi-Request Navigation

Use `###` separators between request blocks. Each block is assigned a stable `file_number` (0-indexed). The cursor position determines which request `Send Request` executes:

- Cursor inside a request block → that request is sent
- Cursor between blocks → nearest request is sent
- Cursor before first request → first request is sent

If no requests are found, the extension displays "No requests found in file."

## Commands

| Command                        | Description                                   |
|--------------------------------|-----------------------------------------------|
| `Zed Rest Client: Send Request`| Execute the request at/nearest the cursor     |
| `Zed Rest Client: Check Tools` | Verify httpyac, kulala-ls, kulala-fmt on PATH |

## Known Limitations

- Grammar requires a full Zed restart after first install for Tree-sitter to compile
- `kulala-fmt` wrapper script writes to a temporary file (not purely stdin/stdout)
- Response display in terminal panel is coming in a future release

## License

MIT