# Great Lakes repair explorer

## Run locally

Run from `cse595/experiments/` inside the NetPacKAT repository. The parser
uses Python 3.10+, the local `inference` package, and Cargo with a Rust 2024
toolchain. It reads saved JSONL files without loading a model.

```sh
python -m analysis.parse_results
open analysis/index.html
```

The second command opens the viewer on macOS. On other platforms, open
`analysis/index.html` in a browser.

The Python command builds and runs `analysis/verify.rs` in release mode
with the repository's KATch² library. Cargo uses the lockfile and its
local cache offline. On a fresh machine, run
`cargo fetch --locked --manifest-path analysis/Cargo.toml` once if
dependencies are missing. Git ignores the build directory. Run
`python -m unittest analysis.test_semantic` for a small integration test.

## How scoring works

**Correct** means KATch² found the symmetric difference between the patch
and the same-language reference empty. This checks both directions of
equivalence. The verifier parses one policy, typechecks and transpiles
NetPacKAT, then desugars the NetKAT expressions before checking them.

- `semantic_match` drives the summary, case list, language indicators and
  verdicts. `exact_match` retains the previous string comparison.
- `verification.status` is `equivalent`, `same_as_buggy`, `different`, or an
  error stage. The verifier checks the reference first. For a valid wrong
  patch, it also checks whether the patch behaves like the buggy input.
- Parse, type, transpilation and desugaring failures on model output count
  as wrong. The viewer displays `verification.message` for these failures.
  Missing responses are excluded from the denominator. An invalid reference
  or mutant, a verifier failure or a failed build stops scoring before output
  files are replaced.
- Index version 3 includes both metrics. Rebuild older results with the
  command above. Choose **Semantic only** to find repairs that passed
  verification with different source text.

## View the saved results

Click **Choose folder** and select `analysis/greatlakes/`, which contains
`index.json` and `cases/`. The browser may describe the folder grant as an
upload. The viewer reads the files locally without a server.

Use the arrow keys or the case list to change cases. Search by case ID, seed
or latest mutation. Click the mutation name to see the entire chain up to
the current order. Switch models, prompt conditions and languages within a
case to inspect individual responses. **Raw response** includes the original reply
and expandable generation metadata.

The viewer reads the index, then only the selected case. If served over
HTTP from this directory, it resolves `greatlakes/index.json` automatically.
Use the folder picker again after regenerating data in local file mode.

## Parser options

The optional arguments are `--manifest` (default `data/evaluation-500/manifest.jsonl`),
`--results` (default `results/greatlakes`) and `--output` (default
`analysis/greatlakes`). Git ignores the generated directory. Rerunning the
parser replaces the generated files. Use a fresh
output directory for a different dataset. Only files listed in the current
index appear in the viewer.

## Data and interpretation

- `greatlakes/index.json` holds run identifiers, counts and case metadata.
  The summary separates 0-shot and 3-shot runs of each model. For older
  records without a `shots` field, the parser identifies the condition by
  matching the saved input hash to the supported prompts.
- `greatlakes/cases/<seed>/chain-NN/order-N.json` holds the specification,
  mutation history, correct and buggy programs in both languages, and the
  original response records with source filenames.
- Responses are joined by run, case ID and language. The parser checks
  prompt hashes against the local inference code and input files. It
  checks each saved patch against the same extractor used at inference.
  An unknown or duplicate response, input drift, or extraction mismatch
  stops generation before writing output.
- Counts in the response filter refer to individual responses. The list
  includes each matching case once and selects a matching response on entry.
  **Token limit** means the recorded finish reason is `length`. **Unchanged text**
  means the saved patch equals the trimmed buggy source character for character.
  Missing and empty responses are separate conditions.
- **Changes only** compares aligned lines, skipping blanks and ignoring
  surrounding whitespace. NetKAT let bindings may be split for readability.
  **Source text** displays the stored strings. Highlights do not establish
  syntax, type correctness or semantic equivalence.
