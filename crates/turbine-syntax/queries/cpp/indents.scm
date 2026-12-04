; inherits: c

(access_specifier) @outdent

; (C++'s range for: a body without braces indented, as C's for's.)
(for_range_loop
  body: (_) @indent
  (#not-kind-eq? @indent "compound_statement")
  (#set! "scope" "all"))
