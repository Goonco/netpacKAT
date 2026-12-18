#import "../settings.typ": *

#let wf = math.op(math.upright(math.sans("WF")))
#let predicate = math.op(math.upright(math.sans("predicate")))
#let fields = math.op(math.upright(math.sans("fields")))
#let lookup = math.op(math.upright(math.sans("lookup")))

#let conclusion(s) = $Gamma ⊢ #s$
#let prem(..items) = items.pos().join($quad$)
#let deriv(p, c, nickname) = [
  $frac(#prem(..p), Gamma tack.r #c) quad (tau dash.en #nickname)$
]

#let pderiv(p, c, nickname) = [
  $frac(#prem(..p), #c) quad (#nickname)$
]

#let subtype = math.class("relation", $"<:"$)

#h1[Type System]

#h2[Type Environments]

$
  Gamma = (Sigma, Pi, Theta)
$

$
  Sigma : bb(X) limits(harpoon.rt)^"fin" bb(S)
  quad
  Pi : bb(X) limits(harpoon.rt)^"fin" bb(T)
  quad
  Theta subset.eq op("dom")(Pi)
$

The NetPacKAT type environment consists of two finite maps and a set.

- The *Schema Environment($Sigma$)* maps packet names to ordered field declarations.
- The *Policy Type environment($Pi$)* maps policy names to their declared packet types.
- The *Predicate Environment ($Theta$)* contains the names of policies classified as predicates.

\

A packet declaration introduces a *fresh packet name $x$* and extends the environment with $Gamma[x = s]$.

$
  Gamma[x = s] = (Sigma[x ↦ s], Pi, Theta) " where" x in.not op("dom")(Sigma)
$

A policy binding extends the environment with $Gamma[x : (tau, rho)]$. Unlike packet declaration, policy names may shadow previously bound policy names.

$
  Gamma[x : (tau, rho)] =
  (Sigma, Pi[x ↦ tau], Theta')
$

where

$
  Theta' =
  cases(
    Theta union lr(\{x\}) & quad predicate_Theta (rho),
    Theta without lr(\{x\}) & quad "otherwise".
  )
$

// A policy binding updates $Pi$ and $Delta$ together, so $op("dom")(Pi) = op("dom")(Delta)$.

#h2[Typing Judgments]

NetPacKAT uses two typing judgments.

$
  Gamma tack.r e : tau
  quad | quad
  Gamma tack.r rho arrow.double.r (hat(tau), F)
$

- *Expression Judgment $Gamma tack.r e : tau$* states that under $Gamma$, the expression $e$ denotes a policy whose declared packet type is $tau$.

\

- *Policy Judgment $Gamma tack.r rho arrow.double.r (hat(tau), F)$* synthesizes two requirements for policy $rho$ under $Gamma$.

  - $hat(tau) in bb(T) union lr(\{⊤\})$ is the nominal packet type required by $rho$.

  - $F subset.eq bb(X)$ is the finite set of field names that the enclosing packet layout must resolve.


#h2[Type Checking]

#let checking-rule(name, premises, result, condition: []) = box(
  inset: (x: 0.55em),
)[
  $display(frac(#prem(..premises), #result)) #condition thick #text(size: 9pt, name)$
]


#h3[Simple Packet Type Well-Formedness]

The judgment $wf_Sigma (sigma)$ states that simple packet type $sigma$ is well formed under the schema environment $Sigma$.

A well-formed schema $s$ declares at least one field and has pairwise distinct field names.

$
  frac(
    s = lr(\{f_1 : beta_1, dots.h, f_k : beta_k\}) quad
    k >= 1 quad
    f_i != f_j " for all " 1 <= i < j <= k,
    wf(s),
  )
$

\

For a named simple packet type $x$, $fields_Sigma (x)$ collects the field names declared in $Sigma(x)$. For a nested simple packet type $x lr(⟨ sigma ⟩)$, $fields_Sigma (x lr(⟨ sigma ⟩))$ is the union of $fields_Sigma (x)$ and $fields_Sigma (sigma)$.

$
  frac(
    Sigma(x) = lr(\{f_1 : beta_1, dots.h, f_k : beta_k\}),
    fields_Sigma (x) = lr(\{f_i | 1 <= i <= k\}),
  )
  quad quad
  frac(
    fields_Sigma (x) = F_1 quad fields_Sigma (sigma) = F_2,
    fields_Sigma (x lr(⟨ sigma ⟩)) = F_1 ∪ F_2,
  )
$

\

A named simple packet type $x$ is well formed if $Sigma(x)$ is a well-formed schema. A nested simple packet type $x lr(⟨ sigma ⟩)$ requires both $x$ and $sigma$ to be well formed and their field-name sets to be disjoint.

$
  frac(Sigma(x) = s quad wf(s), wf_Sigma (x))
  quad quad
  frac(
    wf_Sigma (x) quad wf_Sigma (sigma) quad
    fields_Sigma (x) ∩ fields_Sigma (sigma) = ∅,
    wf_Sigma (x lr(⟨ sigma ⟩)),
  )
$

// $
//   lookup_Sigma (x, f) = Sigma(x)(f)
//   quad quad
//   lookup_Sigma (x lr(⟨ sigma ⟩), f) =
//   cases(
//     lookup_Sigma (x, f) quad & "if" f in fields_Sigma (x),
//     lookup_Sigma (sigma, f) quad & "otherwise",
//   )
// $

// $
//   op("width")(op("Bit")(n)) = n
//   quad
//   op("width")(op("IPv4")) = 32
// $
// $
//   op("Val")(beta) =
//   lr(\{ v in bb(V) | abs(v) <= op("width")(beta) \})
// $

#h3[Packet Type Well-Formedness]

#let compat = math.op(math.upright(math.sans("Compat")))
#let width = math.op("width")

The judgment $wf_Sigma (tau)$ states that packet type $tau$ is well formed under the schema environment $Sigma$.

For a well-formed simple packet type $sigma$, $L_Sigma (sigma)$ maps each field name to its type and bit range. Let $f_1 : beta_1, dots.h, f_k : beta_k$ be its fields in declaration order, from the outermost schema to the innermost. We use $width(op("Bit")(m)) = m$ and $width(op("IPv4")) = 32$.

$
  frac(
    1 <= i <= k quad
    a_i = sum_(j=1)^(i-1) width(beta_j) quad
    b_i = a_i + width(beta_i),
    L_Sigma (sigma)(f_i) = (beta_i, [a_i, b_i)),
  )
$

\

Two well-formed simple packet types are layout compatible if each shared name has the same type and bit range from the start of the packet. Different names may refer to overlapping ranges.

$
  frac(
    L_Sigma (sigma_1)(f) = L_Sigma (sigma_2)(f) quad
    forall f in fields_Sigma (sigma_1) ∩ fields_Sigma (sigma_2),
    compat_Sigma (sigma_1, sigma_2),
  )
$

\

A packet type $tau = sigma_1 med "&" med dots.h med "&" med sigma_n$ with $n >= 1$ is well formed if its components are well formed and pairwise layout compatible. Its layout is the union of their layouts.

$
  frac(
    wf_Sigma (sigma_i) " for all " 1 <= i <= n quad
    compat_Sigma (sigma_i, sigma_j) " for all " 1 <= i < j <= n,
    wf_Sigma (sigma_1 med "&" med dots.h med "&" med sigma_n),
  )
$

$
  L_Sigma (tau) = L_Sigma (sigma_1) ∪ dots.h ∪ L_Sigma (sigma_n)
  quad quad
  fields_Sigma (tau) = op("dom")(L_Sigma (tau))
$

#h3[Predicate Classification]

The judgment $predicate_Theta (rho)$ states that policy $rho$ is syntactically classified as a predicate under the predicate environment $Theta$.

A predicate either drops the input packet or passes it through unchanged. Negation $!rho$ requires a predicate because it swaps these two outcomes.

#let predicate-rule(premise, conclusion) = box(inset: (x: 0.55em))[
  $display(frac(#premise, #conclusion))$
]

#align(center)[
  #block(width: 70%, breakable: false)[
    #set par(leading: 4em)

    #predicate-rule([], $predicate_Theta (f ~ v)$)
    #predicate-rule($c in lr(\{0, 1\})$, $predicate_Theta (c)$)
    #predicate-rule($predicate_Theta (rho)$, $predicate_Theta (!rho)$)
    #predicate-rule($predicate_Theta (rho)$, $predicate_Theta (rho "as" tau)$)
    #predicate-rule(
      $predicate_Theta (rho_1) quad predicate_Theta (rho_2)$,
      $predicate_Theta (rho_1; rho_2)$,
    )
    #predicate-rule(
      $predicate_Theta (rho_1) quad predicate_Theta (rho_2)$,
      $predicate_Theta (rho_1 + rho_2)$,
    )
    #predicate-rule($x in Theta$, $predicate_Theta (x)$)
  ]
]

#h3[Typing Rules for Expressions]

#align(center)[
  #block(width: 70%, breakable: false)[
    #set par(spacing: 3em)

    #checking-rule("EVar", ($Pi(x) = tau$,), $Gamma tack.r x : tau$)

    #checking-rule(
      "EPacket",
      (
        $x in.not op("dom")(Sigma)$,
        $wf(s)$,
        $Gamma[x = s] tack.r e : tau$,
      ),
      $Gamma tack.r "packet" x thick s "in" e : tau$,
    )


    #checking-rule(
      "ELet",
      (
        $wf_Sigma (tau)$,
        $Gamma tack.r rho arrow.double.r (hat(tau), F)$,
        $tau subtype hat(tau)$,
        $F subset.eq fields_Sigma (tau)$,
        $Gamma[x : (tau, rho)] tack.r e : tau'$,
      ),
      $Gamma tack.r "let" x : tau = rho "in" e : tau'$,
    )
  ]
]

#h3[Typing Rules for Policies]

#align(center)[
  #set par(spacing: 3em)

  #checking-rule("PDrop", (), $Gamma tack.r 0 arrow.double.r (⊤, ∅)$)
  #checking-rule("PId", (), $Gamma tack.r 1 arrow.double.r (⊤, ∅)$)
  #checking-rule("PDup", (), $Gamma tack.r "dup" arrow.double.r (⊤, ∅)$)

  #checking-rule(
    "PVar",
    ($Pi(x) = tau$,),
    $Gamma tack.r x arrow.double.r (tau, ∅)$,
  )
  #checking-rule(
    "PTest",
    (),
    $Gamma tack.r f ~ v arrow.double.r (⊤, lr(\{f\}))$,
  )
  #checking-rule(
    "PAssign",
    (),
    $Gamma tack.r f := v arrow.double.r (⊤, lr(\{f\}))$,
  )

  #checking-rule(
    "PNeg",
    (
      $Gamma tack.r rho arrow.double.r (hat(tau), F)$,
      $predicate_Theta (rho)$,
    ),
    $Gamma tack.r !rho arrow.double.r (hat(tau), F)$,
  )
  #checking-rule(
    "PStar",
    ($Gamma tack.r rho arrow.double.r (hat(tau), F)$,),
    $Gamma tack.r rho^* arrow.double.r (hat(tau), F)$,
  )

  #let both = (
    $Gamma tack.r rho_1 arrow.double.r (hat(tau)_1, F_1)$,
    $Gamma tack.r rho_2 arrow.double.r (hat(tau)_2, F_2)$,
    $wf_Sigma (hat(tau)_1 med "&" med hat(tau)_2)$,
  )

  #let combined = $(
    hat(tau)_1 med "&" med hat(tau)_2,
    F_1 ∪ F_2
  )$

  #checking-rule(
    "PSeq",
    both,
    $Gamma tack.r rho_1 ; rho_2 arrow.double.r #combined$,
  )

  #checking-rule(
    "PUnion",
    both,
    $Gamma tack.r rho_1 + rho_2 arrow.double.r #combined$,
  )

  #checking-rule(
    "PAs",
    (
      $Gamma tack.r rho arrow.double.r (hat(tau), F)$,
      $wf_Sigma (tau)$,
      $hat(tau) ⪯ tau$,
      $F subset.eq fields_Sigma (tau)$,
    ),
    $Gamma tack.r rho "as" tau arrow.double.r (tau, ∅)$,
  )
]

#h4[Top Type $top$]

The top type $⊤$ denotes the empty intersection of simple packet types. It represents the absence of nominal requirements and occurs only in synthesized requirements. A `let` annotation or an `as` target must still be a nonempty packet type.

The top type is well formed under every schema environment and is the identity for intersection.

$
  frac(#[], wf_Sigma (⊤))
  quad quad
  ⊤ med "&" med hat(tau) = hat(tau) med "&" med ⊤ = hat(tau)
$

A policy with nominal requirement $⊤$ may still require fields. For example, $f = v$ synthesizes $(⊤, lr(\{f\}))$, so the enclosing layout must provide $f$.

#h3[Packet Type Subtyping and Reinterpretation]

#h4[SubTyping]

#align(center, grid(
  columns: (auto, auto, auto),
  column-gutter: 1em,
  row-gutter: 3em,
  align: center,
  checking-rule("SName", (), $x subtype x$), checking-rule("SPrefix", (), $x lr(⟨ sigma ⟩) subtype x$), checking-rule("STop", (), $tau subtype ⊤$),
  checking-rule(
    "SNested",
    ($sigma_1 subtype sigma_2$,),
    $x lr(⟨ sigma_1 ⟩) subtype x lr(⟨ sigma_2 ⟩)$,
  ),
  checking-rule(
    "SInterL",
    ($tau_i subtype sigma$,),
    $tau_1 med "&" med tau_2 subtype sigma$,
    condition: $thick i in lr(\{1, 2\})$,
  ),
  checking-rule(
    "SInterR",
    ($tau subtype tau_1$, $tau subtype tau_2$),
    $tau subtype tau_1 med "&" med tau_2$,
  ),
))

#h4[Reinterpretation]


#let occurs = math.op(math.upright(math.sans("occurs")))

The judgment $occurs(sigma, sigma')$ holds when the packet names of $sigma$ appear consecutively and in order within $sigma'$.

#align(center)[
  #checking-rule(
    "OHere",
    ($sigma' subtype sigma$,),
    $occurs(sigma, sigma')$,
  )
  #h(1em)
  #checking-rule(
    "OInner",
    ($occurs(sigma, sigma')$,),
    $occurs(sigma, x lr(⟨ sigma' ⟩))$,
  )
]

We write $hat(tau) ⪯ tau$ when every required component occurs in some component of the target packet type $tau$.

$
  hat(tau) ⪯ tau
  quad ⟺ quad
  forall sigma in hat(tau), quad
  exists sigma' in tau, quad
  occurs(sigma, sigma')
$

A single target component may satisfy several requirements at different bit offsets. For example, in $text("IPv4⟨TCP⟩")$, IPv4 starts at offset zero and TCP starts immediately after the IPv4 header. Thus

$
  text("IPv4") med "&" med text("TCP") ⪯ text("IPv4⟨TCP⟩").
$

We interpret $⊤$ as the empty set of nominal requirements. Thus $⊤ ⪯ tau$ holds for every packet type $tau$.
