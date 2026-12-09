(comment) @comment
(string) @string
(number) @number
(variable) @variable.parameter
(status) @variable.builtin
(operator) @operator
(infix_function) @operator
(symbol) @constant
(unquote) @embedded
(interpolation "$(" @punctuation.special ")" @punctuation.special)
(interpolation "${" @punctuation.special "}" @punctuation.special)
; ${name}, ${obj.attr}, and ${name[i]} outside quotes: name is a variable.
((interpolation "${" . (bareword) @variable.parameter . "}")
  (#match? @variable.parameter "^[A-Za-z_][A-Za-z0-9_]*(\\.[A-Za-z_][A-Za-z0-9_]*)*$"))
((interpolation "${" . (bareword) @variable.parameter . (bracket))
  (#match? @variable.parameter "^[A-Za-z_][A-Za-z0-9_]*(\\.[A-Za-z_][A-Za-z0-9_]*)*$"))
(quasi ":(" @punctuation.special)
(process_substitution (procsub_open) @punctuation.special ")" @punctuation.special)

; Redirections (2>f, 3>&1, <<<, &>), a heredoc's start (<<END) and its body.
(redirection) @operator
(heredoc_start) @operator
(heredoc_body) @string

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["," ";"] @punctuation.delimiter

; Keywords: special forms and word operators.
((bareword) @keyword
  (#match? @keyword "^(def|class|if|elif|else|then|while|for|in|try|except|except\\*|finally|with|as|match|case|return|yield|await|async|raise|assert|del|pass|break|continue|global|nonlocal|import|from|do|fn|lambda|quote|quasi|defmacro|defop|recur|loop|rec|inherit|and|or|not|is)$"))

((bareword) @constant.builtin
  (#match? @constant.builtin "^(True|False|None)$"))

; URLs (https://..., http://...).
((bareword) @url
  (#match? @url "^https?://"))

; \cmd: explicit external command.
((bareword) @function.builtin
  (#match? @function.builtin "^\\\\"))

; Definition names (def foo, async def foo, defmacro foo, class Foo).
((line . (bareword) @_kw . (bareword) @function)
  (#match? @_kw "^(def|defmacro|defop)$"))
((line . (bareword) @_kw . (bareword) @type)
  (#eq? @_kw "class"))
((line . (bareword) @_kw . (bareword) @_kw2 . (bareword) @function)
  (#eq? @_kw "async")
  (#eq? @_kw2 "def"))

; Return type annotations (-> None, -> str, -> int).
((operator) @_arrow . (bareword) @type
  (#eq? @_arrow "->"))

; Typed parameters (path:str, mode:int) — split into variable : type in highlight.rs.
((bareword) @type
  (#match? @type "^[A-Za-z_][A-Za-z0-9_]*:[A-Za-z_][A-Za-z0-9_\\[\\]|,.]*$"))

; Spaced assignments first on a line: name = value, x += 1, a.b = 1.
((line . (bareword) @variable . (operator) @_op)
  (#match? @_op "^(=|\\+=|-=|\\*=|/=|//=|%=|\\*\\*=|&=|\\|=|\\^=|<<=|>>=|:=)$"))

; Glued name=value first on a line: an assignment, as name = value.
((line . (bareword) @variable)
  (#match? @variable "^[A-Za-z_][A-Za-z0-9_]*=([^=]|$)"))

; Flags and keyword arguments (exist_ok=True split into property = value in highlight.rs).
((bareword) @attribute
  (#match? @attribute "^--?[A-Za-z]"))
((bareword) @property
  (#match? @property "^[A-Za-z_][A-Za-z0-9_]*="))

; A line's or parenthesized form's first word: the command or function it runs.
(line . (bareword) @function)
(paren "(" . (bareword) @function)
