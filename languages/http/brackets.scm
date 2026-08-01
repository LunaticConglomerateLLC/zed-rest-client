; Bracket matching for HTTP request files.
; Matches braces, brackets, parens, and angle brackets.

("{" @open "}" @close)
("[" @open "]" @close)
("(" @open ")" @close)
("<" @open ">" @close)
