#import "../settings.typ": *

#let nt(s) = box(raw("<") + text(fill: rgb("#0000ff"), raw(s)) + raw(">"))
#let t(s) = box(raw("\"" + s + "\""))
#let buttnot = box(text(fill: rgb("#ff0000"), raw("butnot")))
#let alt = text(fill: rgb("#ff0000"), raw("|"))

#h1[Concrete Syntax]

#let declr(s) = $& #nt(s) && quad colon.double.eq quad$
#let cont = $& && quad quad$

#let rule(name, ..alternatives) = {
  let parts = ()

  for (i, alternative) in alternatives.pos().enumerate() {
    let part = if i == 0 {
      alternative
    } else {
      [#alt #alternative]
    }

    parts.push(box(part))
  }

  (nt(name), $colon.double.eq$, parts.join([ ]))
}

#let grammar-table(..rules) = block(
  above: 1.5em,
  below: 1.5em,
  width: 100%,
  inset: 10pt,
  stroke: 0.5pt + black,
  breakable: false,
)[
  #set par(justify: false, first-line-indent: 0pt)

  #grid(
    columns: (auto, auto, 1fr),
    column-gutter: 0.8em,
    row-gutter: 0.8em,
    align: left + top,
    ..rules.pos().flatten(),
  )
]

The concrete syntax of NetPacKAT is written in a variant of the extended Backus–Naur form (EBNF). The notation #nt("nt") denotes a nonterminal, and #t("t") denotes a terminal. We use #raw("?") for an optional element, and #raw("+") and #raw("*") for one or more and zero or more repetitions, respectively. We use #buttnot to exclude strings from a producible set, and the ellipsis $(dots.h)$ to omit obvious alternatives.

#grammar-table(
  rule(
    "expr",
    [#nt("id")],
    [
      #t("let") #nt("id") #t(":") #nt("packet") #t("=") #nt("policy") #t("in") #nt("expr")
    ],
    [
      #t("packet") #nt("id") #t("{") #nt("schema")#raw("+") #t("}") #t("in") #nt("expr")
    ],
  ),

  rule(
    "schema",
    [#nt("id") #t(":") #nt("field")],
  ),

  rule(
    "field",
    [#t("bits") #t("[") #nt("number") #t("]")],
    [#t("ip4_addr")],
  ),

  rule("literal", [#nt("number")], [#nt("binary")], [#nt("hex")], [#nt("ipv4")]),

  rule(
    "policy",
    [#t("0")],
    [#t("1")],
    [#nt("id")],
    [#nt("id") #t("~") #nt("literal")],
    [#nt("id") #t(":=") #nt("literal")],
    [#t("dup")],
    [#t("!") #nt("policy")],
    [#nt("policy") #t(";") #nt("policy")],
    [#nt("policy") #t("+") #nt("policy")],
    [#nt("policy") #t("*")],
    [#t("(") #nt("policy") #t(")")],
    [#nt("policy") #t("as") #nt("packet")],
  ),

  // Only top-level packets can contain intersections.
  rule(
    "packet",
    [#nt("simple-packet")],
    [#nt("simple-packet") #t("&") #nt("packet")],
  ),

  rule(
    "simple-packet",
    [#nt("id")],
    [#nt("id")#t("<")#nt("simple-packet")#t(">")],
  ),
)

#grammar-table(
  rule("binary", [#t("0b") #nt("bit-digit")#raw("+")]),

  rule("bit-digit", [#t("0")], [#t("1")]),

  rule("hex", [#t("0x") #nt("hex-digit")#raw("+")], [#t("0X") #nt("hex-digit")#raw("+")]),

  rule("hex-digit", [#nt("digit")], [#t("a")], [$dots.h$], [#t("f")], [#t("A")], [$dots.h$], [#t("F")]),

  rule("ipv4", [#nt("number") #t(".") #nt("number") #t(".") #nt("number") #t(".") #nt("number")]),

  rule("digit", [#t("0")], [#t("1")], [$dots.h$], [#t("9")]),

  rule("number", [#nt("digit")#raw("+")]),

  rule("alphabet", [#t("A")], [#t("B")], [$dots.h$], [#t("Z")], [#t("a")], [#t("b")], [$dots.h$], [#t("z")]),

  rule("id_start", [#nt("alphabet")], [#t("_")]),

  rule("id_cont", [#nt("id_start")], [#nt("digit")]),

  rule("id", [#nt("id_start") #nt("id_cont")#raw("*") #buttnot #nt("keyword")]),

  rule(
    "keyword",
    [#t("packet")],
    [#t("let")],
    [#t("bits")],
    [#t("ip4_addr")],
    [#t("in")],
    [#t("dup")],
    [#t("as")],
  ),
)

A program ends with an identifier that refers to a policy bound by `let`.

For policies, operator precedence and associativity are defined as follows. Higher precedence values indicate tighter binding. Parentheses override the default grouping.

#block(width: 100%, breakable: false, above: 1.5em, below: 1.5em)[
  #align(center)[
    #table(
      columns: 3,
      align: center + horizon,
      stroke: 0.5pt + black,
      inset: (x: 12pt, y: 4pt),

      table.header([Operator], [Associativity], [Precedence]),

      [#raw("*"), #raw("as") (postfix)], [left], [4],
      [#raw("!") (prefix)], [right], [3],
      [#raw(";")], [left], [2],
      [#raw("+")], [left], [1],
    )
  ]
]
