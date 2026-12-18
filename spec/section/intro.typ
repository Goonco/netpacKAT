#import "../settings.typ": *

#let code-block(body) = block(
  width: 100%,
  fill: rgb("#F5F5F5"),
  stroke: 0.5pt + rgb("#D9D9D9"),
  inset: (x: 10pt, y: 8pt),
  breakable: false,
  align(left, body),
)

#show figure.caption.where(kind: "code-listing"): it => {
  set text(size: 10pt)
  align(center)[
    #context strong[#it.supplement #it.counter.display(it.numbering).]
    #it.body
  ]
}

#show figure.where(kind: "code-listing"): set block(above: 1.5em, below: 1.5em)
#let listing(caption, body) = figure(
  code-block(body),
  kind: "code-listing",
  supplement: [Code Example],
  caption: caption,
  gap: 5pt,
)

#h1[Problem specification]

A network operator wants to accept only IPv4 packets addressed to the server at `10.0.0.1`. On a link carrying untagged Ethernet frames, the following NetKAT policy in KATch² checks the EtherType and then the destination address. Bit offsets start at the first bit of the destination MAC address.

#listing([Filtering traffic to the server on an untagged link])[
  ```text
  let macs     = &x[0..96] in
  let eth_type = &x[96..112] in
  let ip_dst   = &x[240..272] in

  let is_ipv4      = eth_type ~ 0x0800 in
  let to_server = ip_dst ~ 10.0.0.1 in

  is_ipv4; to_server
  ```
]

On a second link, each frame carries one IEEE 802.1Q VLAN tag. The operator checks the tag protocol identifier (`tpid`) and the inner EtherType, then reuses `to_server` with its original definition of `ip_dst`.

#listing([Reusing the destination filter on a VLAN-tagged link])[
  ```text
  let macs     = &x[0..96] in
  let tpid     = &x[96..112] in
  let eth_type = &x[128..144] in
  let ip_dst   = &x[240..272] in

  let is_tagged_ipv4 = tpid ~ 0x8100; eth_type ~ 0x0800 in
  let to_server   = ip_dst ~ 10.0.0.1 in

  is_tagged_ipv4; to_server
  ```
]

Both programs compile. However, for the tagged link, `to_server` now accepts packets *from* the server. The 32-bit VLAN tag shifts the IPv4 header by exactly the width of one IPv4 address. The source address now occupies `x[240..272]`, the former location of the destination address.

#align(center)[
  #let reused = table.cell(fill: rgb("#E2EAF2"))[`x[240..272]`]
  #table(
    columns: 4,
    align: (left, center, center, center),
    stroke: 0.5pt + black,
    inset: (x: 12pt, y: 4pt),
    table.header([*Frame layout*], [*IPv4 start*], [*Source address*], [*Destination address*]),
    [Untagged], [Bit 112], [`x[208..240]`], reused,
    [One VLAN tag], [Bit 144], reused, [`x[272..304]`],
  )
]

For example, the filter drops a tagged packet from `10.0.0.2` to `10.0.0.1` and accepts a packet with the addresses reversed. In KATch², `ip_dst` simply names a range of bits. Both addresses fit in 32 bits, so checking the width of the comparison cannot expose the mistake.

#block(sticky: true)[
  NetPacKAT extends NetKAT with packet types that describe the layout each policy assumes. In the declarations below, `macs` groups the two MAC addresses, and `before_src` groups the IPv4 fields preceding the source address. The VLAN tag consists of `tpid` and the tag control information (`tci`).
]

#listing([NetPacKAT rejects the use of `to_server` in `main`])[
  ```text
  packet Ethernet {
    macs: bits[96]
    eth_type: bits[16]
  } in

  packet TaggedEthernet {
    macs: bits[96]
    tpid: bits[16]
    tci: bits[16]
    eth_type: bits[16]
  } in

  packet IPv4 {
    before_src: bits[96]
    ip_src: ip4_addr
    ip_dst: ip4_addr
  } in

  let tagged_ipv4 : TaggedEthernet<IPv4> =
    tpid ~ 0x8100; eth_type ~ 0x0800
  in
  let to_server : Ethernet<IPv4> = ip_dst ~ 10.0.0.1 in
  let main : TaggedEthernet<IPv4> = tagged_ipv4; to_server in
  main
  ```
]

The type checker rejects `tagged_ipv4; to_server` because `main` provides the layout `TaggedEthernet<IPv4>` and `to_server` requires `Ethernet<IPv4>`. Both layouts contain an `ip_dst` field of type `ip4_addr`, but they place it at different offsets.

The NetPacKAT prototype lets the operator define `to_server` relative to the IPv4 header and use `as` to locate that header in each frame. The following bindings reuse the packet declarations above.

#listing([Reusing one IPv4 policy across both Ethernet layouts])[
  ```text
  let to_server : IPv4 = ip_dst = 10.0.0.1 in

  let untagged : Ethernet<IPv4> =
    eth_type ~ 0x0800; (to_server as Ethernet<IPv4>)
  in
  let tagged : TaggedEthernet<IPv4> =
    tpid ~ 0x8100; eth_type ~ 0x0800;
    (to_server as TaggedEthernet<IPv4>)
  in
  tagged
  ```
]

Within IPv4, `ip_dst` occupies bits `[128..160]`. The compiler adds the outer header width to obtain `x[240..272]` in `untagged` and `x[272..304]` in `tagged`.

The final identifier selects `tagged` for the second link. Packet types determine which bits each field access reads. The operator still writes the tests on `tpid` and `eth_type` that select VLAN-tagged IPv4 traffic.
