#import "../settings.typ": *

#h1[Abstract Syntax]

#h2[Core Syntax]

The abstract syntax of NetPacKAT is defined as follows:

#block(breakable: true)[
  #let tag(name) = raw("(" + name + ")")
  #let bar = ([], [], $|$)

  #grid(
    columns: (auto, auto, auto, auto, auto),
    column-gutter: (1em, 0.6em, 0.4em, 1.2em),
    rows: 1.2em,
    row-gutter: 0.2em,
    align: (left, left, center, left, left),

    [*Expressions*], $bb(E) ∋ e$, $colon.double.eq$,
    $x$, tag("EVar"),
    ..bar, $text("packet") x thick s text("in") e$, tag("EPacket"),
    ..bar, $text("let") x : tau = rho text("in") e$, tag("ELet"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Schemas*], $bb(S) ∋ s$, $colon.double.eq$,
    $lr(\{x_1 : beta_1, dots.h, x_k : beta_k\})$, tag("RSchema"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Simple Packet*], $bb(T)_"s" ∋ sigma$, $colon.double.eq$,
    $x$, tag("STName"),
    ..bar, $x lr(⟨ sigma ⟩)$, tag("STApp"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Packet*], $bb(T) ∋ tau$, $colon.double.eq$,
    $sigma_1 med "&" med dots.h med "&" med sigma_n quad (n >= 1)$,
    tag("TInter"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Policies*], $bb(P) ∋ rho$, $colon.double.eq$,
    $0$, tag("PDrop"),
    ..bar, $1$, tag("PId"),
    ..bar, $x$, tag("PVar"),
    ..bar, $x ~ v$, tag("PTest"),
    ..bar, $x := v$, tag("PAssign"),
    ..bar, $text("dup")$, tag("PDup"),
    ..bar, $!rho$, tag("PNeg"),
    ..bar, $rho_1 ; rho_2$, tag("PSeq"),
    ..bar, $rho_1 + rho_2$, tag("PUnion"),
    ..bar, $rho^*$, tag("PStar"),
    ..bar, $rho text("as") tau$, tag("PAs"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Field*], $bb(B) ∋ beta$, $colon.double.eq$,
    $op("Bit")(n)$, tag("BBit"),
    ..bar, $op("IPv4")$, tag("BIPv4"),

    grid.cell(colspan: 5)[#v(0.3em)],

    [*Identifiers*], $x$, $in$,
    $bb(X)$, tag("Identifier"),

    [*Bit Widths*], $n$, $in$,
    $bb(Z)_(> 0)$, tag("BitWidth"),

    [*Field Values*], $v$, $in$,
    $bb(V) = lr(\{0, 1\})^+$, tag("BitString"),
  )
]

A simple packet type $sigma$ is a packet name or a nesting of packet names. A packet type $tau$ is an intersection of one or more simple packet types. For example, `Ethernet<IPv4>` is a simple packet type, and `Ethernet<IPv4> & Ethernet<ARP>` combines two simple packet types.

We identify a packet type with a nonempty finite set of simple packet types. Consequently, intersection is associative, commutative, and idempotent. We write $sigma$ for the singleton intersection $lr(\{sigma\})$ whenever a packet type is expected.

#h2[Literal Desugaring]

#block(
  width: 100%,
  fill: rgb("#FDECEC"),
  stroke: 0.5pt + rgb("#D47777"),
  radius: 4pt,
  inset: (x: 10pt, y: 8pt),
  breakable: false,
)[
  #text(fill: rgb("#f00"))[*Warning.*] The specification defines literal desugaring so that all field values can be written uniformly as $v$.

  *Literal desugaring and field-value width and type checks are currently unimplemented in the type checker*. For example, a binary literal can be assigned to an `ip4_addr` field without either check.
]

#let denote(body) = $lr(⟦ #body ⟧)_("lit")$
#let val = math.op("val")
#let bin = math.op("bin")

Each valid field literal $ell$ denotes a nonempty bit string #denote($ell$). Let $val_b(s)$ be the value of a digit string $s$ in base $b$, and let $bin(n)$ be the binary representation of $n$ without leading zeros. Zero is represented by the single bit `0`.

$
             #denote($s$) & = bin(val_10(s)) \
  #denote($text("0b") s$) & = bin(val_2(s)) \
  #denote($text("0x") s$) & = #denote($text("0X") s$) = bin(val_16(s)) \
       #denote($a.b.c.d$) & = bin(256^3 a + 256^2 b + 256 c + d)
$

In the IPv4 equation, $a$, $b$, $c$, and $d$ on the right-hand side are the decimal values of the four octets. Each must be between 0 and 255, inclusive.
