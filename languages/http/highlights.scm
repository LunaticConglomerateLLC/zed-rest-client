; Syntax highlighting queries for HTTP request files.
; Targets rest-nvim/tree-sitter-http grammar node names.

; HTTP method keywords (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
(method) @function.method

; Request target URL
(target_url) @string.special.url

; Header field names
(header name: (name) @property)

; Header field values
(header value: (value) @string)

; Comments
(comment) @comment

; Request separators (###)
(request_separator) @comment.documentation

; JSON body content
(json_body) @string.special

; XML body content
(xml_body) @string.special

; GraphQL body content
(graphql_body) @string.special
