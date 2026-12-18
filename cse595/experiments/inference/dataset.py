"""Read the inference inputs from a Rust-exported mutation dataset."""

import json
from dataclasses import dataclass
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "data" / "evaluation-500" / "manifest.jsonl"


@dataclass(frozen=True)
class Request:
    id: str
    language: str
    specification: str
    source: str

    @property
    def key(self) -> tuple[str, str]:
        return self.id, self.language


def _read(path: Path) -> str:
    text = path.read_text(encoding="utf-8").strip()
    if not text:
        raise ValueError(f"Empty input: {path}")
    return text


def load_requests(pairs: int = 1, case: str | None = None) -> list[Request]:
    """Select pairs before expanding them into independent conversations."""
    selected = []
    seen = set()
    with MANIFEST.open(encoding="utf-8") as manifest:
        for line in manifest:
            row = json.loads(line)
            case_id = row["id"]
            if case_id in seen:
                raise ValueError(f"Duplicate manifest id: {case_id}")
            seen.add(case_id)
            if case is not None and case_id != case:
                continue
            if len(selected) < pairs:
                selected.append(row)

    if case is not None and not selected:
        raise ValueError(f"Unknown case: {case}")
    if not 1 <= pairs <= len(seen):
        raise ValueError(f"Expected between 1 and {len(seen)} pairs")

    # Only the specification and one mutant are visible to each model call.
    requests = []
    for row in selected:
        spec = _read(MANIFEST.parent / row["specification"])
        for language in ("netkat", "netpackat"):
            source = _read(MANIFEST.parent / row[language])
            requests.append(Request(row["id"], language, spec, source))
    return requests
