; Embedded language injection for HTTP request files.
; Applies JSON/XML highlighting inside body blocks.

; Inject JSON syntax highlighting into JSON body blocks
(json_body) @injection.content
  (#set! injection.language "json")

; Inject XML syntax highlighting into XML body blocks
(xml_body) @injection.content
  (#set! injection.language "xml")
