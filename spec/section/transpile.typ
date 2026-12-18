#import "../settings.typ": *
#import "./type-systems.typ": checking-rule

#let subst = math.op(math.upright(math.sans("subst")))
#let resolve = math.op(math.upright(math.sans("resolve")))
#let alias = math.op(math.upright(math.sans("alias")))
#let bits = math.op(math.upright(math.sans("bits")))
#let size = math.op(math.upright(math.sans("size")))
#let bind = math.op(math.upright(math.sans("bind")))
#let transpile = math.op(math.upright(math.sans("transpile")))

#h1[Transpilation]

NetPacKAT translates a well-typed expression $e$ into a KATch² expression $E$. The transpiler first replaces policy references with their definitions. It then interprets each resulting policy in the layout of its enclosing `let`. This order lets the same policy body refer to different bit ranges at different use sites.

#align(center)[
  #checking-rule(
    "Transpile",
    (
      $(∅, ∅, ∅) tack.r e : tau$,
      $resolve_∅ (e) = e'$,
      $∅, ∅ tack.r e' ⇓ E$,
    ),
    $transpile(e) = E$,
  )
]

The first premise checks the original program while its policy names and type annotations are still available. The second resolves policy variables. The third lowers the resolved expression, starting with empty schema and alias environments. Translation is partial because lowering also checks literal encodings and widths.

#h2[Policy Variable Resolution]

Let $bb(P)_0$ be the set of policies with no occurrences of `PVar`. The environment $Delta : bb(X) limits(harpoon.rt)^"fin" bb(P)_0$ maps each bound policy name to its fully resolved body.

#h3[Substitution in Policies]

The function $subst_Delta$ replaces each policy variable $x$ by $Delta(x)$. A lookup is undefined if $x in.not op("dom")(Delta)$. Substitution preserves all other constructors. We write $ell$ in place of the abstract value $v$ to retain the source literal and its explicit width until lowering.

$
                           subst_Delta (c) & = c                                                    && quad "for" c in lr(\{0, 1, "dup", f = ell, f := ell\}) \
                           subst_Delta (x) & = Delta(x) \
                        subst_Delta (!rho) & = !subst_Delta (rho) \
                       subst_Delta (rho^*) & = lr((subst_Delta (rho)))^* \
                subst_Delta (rho "as" tau) & = subst_Delta (rho) "as" tau \
  subst_Delta (rho_1 circle.stroked rho_2) & =
                                             subst_Delta (rho_1) circle.stroked subst_Delta (rho_2) && quad "for" circle.stroked in lr(\{";", +\})
$

#h3[Resolution of Expressions]

The final identifier selects the result of the program. It remains an expression variable even after every reference inside a policy has been expanded.

$
                           resolve_Delta (x) & = x \
   resolve_Delta ("packet" x thick s "in" e) & =
                                               "packet" x thick s "in" resolve_Delta (e) \
  resolve_Delta ("let" x : tau = rho "in" e) & =
                                               "let" x : tau = rho' "in" resolve_(Delta[x ↦ rho']) (e)
$

In the last equation, $rho' = subst_Delta (rho)$. The new binding takes effect only in $e$. For example, in `let p : H = !p in ...`, the occurrence of `p` under negation refers to the preceding binding. Later bindings cannot change the meaning of a body already stored in $Delta$.

#pagebreak(weak: true)
#h2[Policy Lowering]

The judgment $L tack.r rho ⇓ (p, N)$ translates a resolved policy $rho in bb(P)_0$ into a KATch² policy $p$ and a finite map $N$ from the aliases it needs to their bit ranges. The enclosing `let` supplies the layout $L = L_Sigma (tau)$ defined in the type system.

$
  L_Sigma (sigma_1 med "&" med dots.h med "&" med sigma_n)
  = union.big_(i=1)^n L_Sigma (sigma_i)
$

Each component starts at bit zero. Layout compatibility ensures that shared field names have identical types and ranges. For example, if `H`, `A` and `B` contain one field each of widths 8, 4 and 8, then `H<A> & H<B>` places the shared header at $[0, 8)$ and the two payload fields at $[8, 12)$ and $[8, 16)$.

#h3[Field Accesses]

For a field $f$ at $[a, b)$, $alias(f, a, b)$ is the identifier formed by joining $f$, $a$ and $b$ with underscores, as in `ip_dst_240_272`. The test $f = ell$ corresponds to the parser's `~` operator. Tests and assignments share the same lookup and width check.

#align(center)[
  #checking-rule(
    "Field",
    (
      $L(f) = (beta, [a, b))$,
      $u = bits(ell)$,
      $abs(u) <= b - a$,
      $y = alias(f, a, b)$,
    ),
    $L tack.r (f, ell) ⇓ (y, u, lr(\{y ↦ [a, b)\}))$,
  )
]

#align(center)[
  #checking-rule(
    "LTest",
    ($L tack.r (f, ell) ⇓ (y, u, N)$,),
    $L tack.r f = ell ⇓ (y med "~" med u, N)$,
  )
  #h(2em)
  #checking-rule(
    "LAssign",
    ($L tack.r (f, ell) ⇓ (y, u, N)$,),
    $L tack.r f := ell ⇓ (y := u, N)$,
  )
]

#h3[Literal Encoding]

Let $n$ be the unsigned value of $ell$ and $s$ its digits excluding any base prefix. Integer values must fit in 128 unsigned bits. For an IPv4 address, each octet must be in $[0, 255]$ and the first octet is the most significant. The vector $bits(ell)$ stores the least significant bit first.

$
  size(ell) = cases(
    abs(op("bin")(n)) & quad "decimal",
    abs(s) & quad "binary",
    4 abs(s) & quad "hexadecimal",
    32 & quad "IPv4",
  )
  quad quad
  bits(ell) = lr(⟨ floor(n / 2^i) mod 2 ⟩)_(i=0)^(size(ell) - 1)
$

Here $op("bin")(0)$ is the single bit `0`. A missing field, invalid literal or excessive width makes lowering fail. For example, `0x001` occupies 12 bits and fails for an 8-bit field, whereas `1` fits. KATch² zero-extends shorter vectors during desugaring for both exact matches and assignments.

#h3[Policy Operators]

#align(center)[
  #set par(spacing: 1.6em)
  #checking-rule("LAtom", ($c in lr(\{0, 1, "dup"\})$,), $L tack.r c ⇓ (c, ∅)$)
  #checking-rule("LNeg", ($L tack.r rho ⇓ (p, N)$,), $L tack.r !rho ⇓ (!p, N)$)
  #checking-rule("LStar", ($L tack.r rho ⇓ (p, N)$,), $L tack.r rho^* ⇓ (p^*, N)$)

  #checking-rule(
    "LBinary",
    ($L tack.r rho_1 ⇓ (p_1, N_1)$, $L tack.r rho_2 ⇓ (p_2, N_2)$),
    $L tack.r rho_1 circle.stroked rho_2 ⇓ (p_1 circle.stroked p_2, N_1 ∪ N_2)$,
    condition: $quad circle.stroked in lr(\{";", +\})$,
  )
  #h(1em)
  #checking-rule(
    "LAs",
    ($L tack.r rho ⇓ (p, N)$,),
    $L tack.r rho "as" tau' ⇓ (p, N)$,
  )
]

The type checker has already validated each `as` target. Rule LAs erases the annotation and keeps $L$ unchanged. Every range in $L$ is already relative to the start of the enclosing packet.

#pagebreak(weak: true)
#h2[Expression Lowering]

The judgment $Sigma, D tack.r e ⇓ E$ translates a resolved expression $e$ under the schema environment $Sigma$ and the map $D$ of bit-range aliases already in scope. Packet declarations extend $Sigma$ and disappear from the output. The final identifier and every policy binding remain in the output.

#h3[Alias Bindings]

For each policy, let $N$ be the map computed by policy lowering. The map $A = N without D$ contains the entries of $N$ whose name and range do not already occur together in $D$. Here we treat finite maps as sets of key–value pairs. Since an alias includes both endpoints, equal aliases always denote equal ranges.

Order the entries $y_i ↦ [a_i, b_i)$ of $A$ by increasing $a_i$, breaking ties lexicographically by $y_i$. The function $bind(A, E)$ nests the corresponding KATch² declarations around $E$ in that order. For an empty map, $bind(∅, E) = E$.

$
  bind(A, E) =
  "let" y_1 = "&x[" a_1 ".." b_1 "]" "in" dots.h
  "let" y_n = "&x[" a_n ".." b_n "]" "in" E
$

#h3[Lowering Rules]

#align(center)[
  #set par(spacing: 1.8em)
  #checking-rule("LVar", (), $Sigma, D tack.r x ⇓ x$)
  #h(2em)
  #checking-rule(
    "LPacket",
    ($Sigma[x ↦ s], D tack.r e ⇓ E$,),
    $Sigma, D tack.r "packet" x thick s "in" e ⇓ E$,
  )

  #checking-rule(
    "LLet",
    (
      $L_Sigma (tau) tack.r rho ⇓ (p, N)$,
      $A = N without D$,
      $Sigma, D ∪ A tack.r e ⇓ E$,
    ),
    $Sigma, D tack.r "let" x : tau = rho "in" e ⇓
    bind(A, "let" x = p "in" E)$,
  )
]

Rule LLet places each new alias immediately before the first policy that uses it. This makes the alias available to both the definition and the remaining program.

#h3[Nested Reinterpretation Example]

#block(fill: rgb("#F5F5F5"), inset: 9pt, width: 100%)[
  ```text
  packet A { a: bits[8] } in
  packet B { b: bits[16] } in
  packet C { c: bits[4] } in
  let p : C = c ~ 0xA in
  let q : A<B<C>> = (p as B<C>) as A<B<C>> in q
  ```
]

Resolution replaces `p` in `q` with `c ~ 0xA`. In `p`, field `c` starts at bit zero. In `q`, the two outer headers occupy #box[$8 + 16 = 24$] bits. Both applications of LAs use the layout of `A<B<C>>`, so `c` starts at bit 24 throughout the body of `q`. The transpiler therefore generates two distinct KATch² aliases for `c`.

#block(fill: rgb("#F5F5F5"), inset: 9pt, width: 100%)[
  ```text
  let c_0_4 = &x[0..4] in
  let p = c_0_4 ~ 0xA in
  let c_24_28 = &x[24..28] in
  let q = c_24_28 ~ 0xA in q
  ```
]
