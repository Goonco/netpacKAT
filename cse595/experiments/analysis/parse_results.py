"""Join saved repairs with their manifest and check semantic equivalence using KATch²."""

import argparse
import json
import re
import subprocess
from collections import Counter
from pathlib import Path

from inference.dataset import MANIFEST, ROOT, Request
from inference.prompt import SHOT_OPTIONS, extract_patch, messages
from inference.run import digest

LANGUAGES = ("netkat", "netpackat")
HERE = Path(__file__).resolve().parent
VERDICTS = {
    "equivalent", "same_as_buggy", "different", "parse_error",
    "type_error", "transpile_error", "desugar_error",
}


def records(path):
    with path.open(encoding="utf-8") as source:
        for number, line in enumerate(source, 1):
            if not line.strip():
                continue
            where = f"{path}:{number}"
            try:
                record = json.loads(line)
            except json.JSONDecodeError as exc:
                raise ValueError(f"{where}: {exc}") from exc
            if not isinstance(record, dict):
                raise ValueError(f"{where}: expected a JSON object")
            yield where, record


def read_source(root, name):
    path = (root / name).resolve()
    if not path.is_relative_to(root):
        raise ValueError(f"Source outside dataset: {name}")
    text = path.read_text(encoding="utf-8").strip()
    if not text:
        raise ValueError(f"Empty source: {path}")
    return text


def read_cases(manifest):
    root = manifest.resolve().parent
    cases = {}
    for where, row in records(manifest):
        case_id = row["id"]
        # IDs become paths under cases/. Only allow the exporter's three components.
        if not re.fullmatch(r"[\w.-]+/chain-\d+/order-\d+", case_id) or case_id.startswith("."):
            raise ValueError(f"{where}: invalid case ID {case_id!r}")
        if case_id in cases:
            raise ValueError(f"{where}: duplicate manifest ID {case_id}")
        if not row["mutations"] or len(row["mutations"]) != row["order"]:
            raise ValueError(f"{where}: inconsistent mutation history for {case_id}")
        cases[case_id] = {
            **{k: row[k] for k in ("id", "seed", "chain", "order", "parent_id", "mutations")},
            "specification": read_source(root, row["specification"]),
            "correct": {lang: read_source(root, row["correct_" + lang]) for lang in LANGUAGES},
            "buggy": {lang: read_source(root, row[lang]) for lang in LANGUAGES},
            "responses": [],
        }
    if not cases:
        raise ValueError(f"No cases in {manifest}")
    return cases


def prompt_shots(request, row, where):
    # Older runners did not store the shot count. Require the original prompt
    # hash to match even when inferring it from a legacy JSONL record.
    options = (row["shots"],) if "shots" in row else SHOT_OPTIONS
    for shots in options:
        if type(shots) is int and shots in SHOT_OPTIONS:
            if row["input_sha256"] == digest(messages(request, shots)):
                return shots
    raise ValueError(f"{where}: input hash mismatch for {request.id} / {request.language}")


def join_responses(cases, paths):
    runs = {}
    seen = set()
    for path in paths:
        for where, row in records(path):
            case = cases.get(row["id"])
            lang, run = row["language"], row["run"]
            if case is None or lang not in LANGUAGES:
                raise ValueError(f"{where}: unknown input {row['id']} / {lang}")
            key = (run, case["id"], lang)
            if key in seen:
                raise ValueError(f"{where}: duplicate response {key}")
            seen.add(key)
            request = Request(case["id"], lang, case["specification"], case["buggy"][lang])
            shots = prompt_shots(request, row, where)
            info = {"run": run, "model": row["model"], "shots": shots}
            if runs.setdefault(run, info) != info:
                raise ValueError(f"{where}: inconsistent model or shot count for run {run}")
            if not isinstance(row["raw"], str) or row["patch"] != extract_patch(row["raw"]):
                raise ValueError(f"{where}: patch differs from the inference extractor")
            if not isinstance(row["finish"], str):
                raise ValueError(f"{where}: missing finish reason")
            # Compare the stored strings before any formatting for display.
            case["responses"].append({
                **row,
                "shots": shots,
                "source_file": path.name,
                "exact_match": row["patch"] == case["correct"][lang],
            })
    if not runs:
        raise ValueError("No inference responses found")
    return list(runs.values())


def verify_responses(cases):
    """Run one local Rust process for the batch, with one reply per input line."""
    requests, responses = [], []
    for case in cases.values():
        for row in case["responses"]:
            lang = row["language"]
            requests.append(json.dumps({
                "id": f"{case['id']} / {lang} / {row['run']}",
                "language": lang,
                "correct": case["correct"][lang],
                "buggy": case["buggy"][lang],
                "patch": row["patch"],
            }))
            responses.append(row)

    print(f"Checking {len(responses)} repairs with KATch²...", flush=True)
    proc = subprocess.run(
        ["cargo", "run", "--offline", "--locked", "--release", "--quiet",
         "--manifest-path", str(HERE / "Cargo.toml")],
        input="\n".join(requests) + "\n", stdout=subprocess.PIPE, encoding="utf-8",
    )
    if proc.returncode:
        raise ValueError(f"KATch² exited with code {proc.returncode}. No results were written.")
    for row, line in zip(responses, proc.stdout.splitlines(), strict=True):
        check = json.loads(line)
        if check["status"] not in VERDICTS:
            raise ValueError(f"Unexpected KATch² verdict: {check}")
        row["verification"] = check
        row["semantic_match"] = check["status"] == "equivalent"


def make_index(cases, runs):
    """Keep zero-shot and few-shot results for the same model separate."""
    entries = []
    counts = Counter(correct=0, wrong=0, missing=0, exact_match=0)
    labels = {
        item["run"]: (f"{item['model']} · {item['shots']}-shot"
                      if "shots" in item else item["model"])
        for item in runs
    }
    summary = {
        label: {
            lang: {"correct": 0, "wrong": 0, "missing": 0, "exact_match": 0}
            for lang in LANGUAGES
        }
        for label in labels.values()
    }
    for case in cases.values():
        rows = {(r["run"], r["language"]): r for r in case["responses"]}
        flags = {}
        for item in runs:
            run = item["run"]
            for lang in LANGUAGES:
                row = rows.get((run, lang))
                group = summary[labels[run]][lang]
                if row is None:
                    verdict = "missing"
                else:
                    verdict = "correct" if row["semantic_match"] else "wrong"
                group[verdict] += 1
                states = [verdict]
                if row is not None:
                    counts["responses"] += 1
                    if row["exact_match"]:
                        group["exact_match"] += 1
                        states.append("exact_match")
                    elif row["semantic_match"]:
                        states.append("semantic_only")
                    if not row["semantic_match"]:
                        states.append(row["verification"]["status"])
                    if row["finish"] == "length":
                        states.append("length")
                    if not row["patch"].strip():
                        states.append("empty")
                    if row["patch"] == case["buggy"][lang]:
                        states.append("unchanged")
                for state in states:
                    flags.setdefault(state, []).append({"run": run, "language": lang})
                    counts[state] += 1
        entries.append({
            **{k: case[k] for k in ("id", "seed", "chain", "order")},
            "mutation": case["mutations"][-1]["kind"],
            "flags": flags,
        })
    return {
        "version": 3,
        "metric": "semantic_equivalence",
        "runs": runs,
        "counts": dict(counts),
        "summary": summary,
        "cases": entries,
    }


def score_text(stats):
    total = stats["correct"] + stats["wrong"]
    rate = f"{stats['correct'] / total:.2%}" if total else "—"
    return (f"{stats['correct']}/{total} correct ({rate}), {stats['wrong']} wrong, "
            f"{stats['missing']} missing, {stats['exact_match']} exact")


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".json.tmp")
    temporary.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def build(manifest, results, output):
    cases = read_cases(manifest)
    runs = join_responses(cases, sorted(results.glob("*.jsonl")))
    verify_responses(cases)
    index = make_index(cases, runs)
    # Validate the entire join before publishing any files. Write the index last.
    for case_id, case in cases.items():
        write_json(output / "cases" / f"{case_id}.json", case)
    write_json(output / "index.json", index)
    return index


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=MANIFEST)
    parser.add_argument("--results", type=Path, default=ROOT / "results" / "greatlakes")
    parser.add_argument("--output", type=Path, default=HERE / "greatlakes")
    args = parser.parse_args()
    try:
        index = build(args.manifest, args.results, args.output)
    except (OSError, KeyError, TypeError, ValueError) as exc:
        parser.error(str(exc))
    stats = index["counts"]
    print(f"{len(index['cases'])} cases, {len(index['runs'])} runs, {stats['responses']} responses")
    for model, scores in index["summary"].items():
        print(model)
        for lang, group in scores.items():
            print(f"  {lang}: {score_text(group)}")
    print(f"Overall semantic equivalence: {score_text(stats)}")
    print(", ".join(f"{stats.get(k, 0)} {k}" for k in sorted(VERDICTS - {"equivalent"})))
    print(", ".join(f"{stats.get(k, 0)} {k}" for k in ("empty", "length", "unchanged")))
    print(args.output / "index.json")


if __name__ == "__main__":
    main()
