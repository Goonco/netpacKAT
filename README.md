# NetPacKAT

NetPacKAT is a typed extension of NetKAT that supports structured
packet definitions and type-safe network policies.

For a detailed definition of the language, see the
[formal specification](spec/spec.pdf).

## Getting Started

## Getting Started

### Requirements

- Rust (Edition 2024)
- Cargo

### Build

```bash
cargo build
```

To build with all available features:

```bash
cargo build --all-features
```

## Usage

```bash
netpackat <command> <file.nk2> [seed]
```

| Command     | Description                              | Required Feature |
|-------------|------------------------------------------|------------------|
| `typecheck` | Type check a NetPacKAT program           | None             |
| `transpile` | Translate a NetPacKAT program into NetKAT | `katch`          |
| `mutate`    | Generate a mutated NetPacKAT program     | `mutate`         |

### 1. Type Checking

Parse a NetPacKAT program and check whether it is well-typed.

```bash
cargo run -- typecheck <file.nk2>
```

#### Example (Accepted)

```bash
cargo run -- typecheck examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2
```

Output:

```text
examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2: OK
```

#### Example (Rejected)

```bash
cargo run -- typecheck examples/06_reject_unknown_field.nk2
```

Output:

```text
examples/06_reject_unknown_field.nk2: type error: Unknown field 'unknown_dst' in Packet({Name("IPv4")})
```

### 2. Transpilation

Translate a NetPacKAT program into a NetKAT expression using
[KATch2](https://github.com/julesjacobs/KATch2).

Requires the `katch` feature.

```bash
cargo run --features katch -- transpile <file.nk2>
```

#### Example

```bash
cargo run --features katch -- transpile examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2
```

The resulting NetKAT expression is printed to standard output.

To save the result to a file:

```bash
cargo run --features katch -- transpile examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2 > output.nk
```

### 3. Mutation

Generate a single well-typed mutation of a NetPacKAT program.

Requires the `mutate` feature.

```bash
cargo run --features mutate -- mutate <file.nk2> [seed]
```

| Argument | Description                            | Default  |
|----------|----------------------------------------|----------|
| `file`   | Path to the input NetPacKAT program    | Required |
| `seed`   | Unsigned 64-bit integer for randomness | `0`      |

#### Example

Using the default seed:

```bash
cargo run --features mutate -- mutate examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2
```

Using a specific seed:

```bash
cargo run --features mutate -- mutate examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2 42
```

The mutated program is printed to standard output.

To save the mutation to a file:

```bash
cargo run --features mutate -- mutate examples/01_accept_ipv4_as_untagged/01_accept_ipv4_as_untagged.nk2 42 > mutant.nk2
```

If no valid mutation can be generated, the command reports an error.

## Examples

The [`examples/`](examples/) directory contains sample NetPacKAT
programs demonstrating both accepted and rejected policies.

- `*_accept_*` — programs expected to pass type checking.
- `*_reject_*` — programs expected to fail type checking.

## Testing

Run the default test suite:

```bash
cargo test
```

Run tests with all features enabled:

```bash
cargo test --all-features
```

## Exit Codes

| Code | Description                                             |
|------|---------------------------------------------------------|
| `0`  | Success                                                 |
| `1`  | File, parsing, type checking, transpilation, or mutation error |
| `2`  | Invalid arguments, invalid seed, or missing feature      |
