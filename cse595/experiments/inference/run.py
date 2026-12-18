"""Run from experiments/ with python -m inference.run mock or hf."""

import argparse
import hashlib
import json
from dataclasses import asdict
from pathlib import Path

from .backend import REVISIONS, Completion, LocalQwen
from .dataset import ROOT, load_requests
from .prompt import (
    DEFAULT_SHOTS, SHOT_OPTIONS, SYNTAX, SYSTEM, extract_patch, messages, prompt_prefix,
)


def parse_args():
    parser = argparse.ArgumentParser(description="Smoke-test paired policy repair.")
    parser.add_argument("backend", choices=("mock", "hf"))
    select = parser.add_mutually_exclusive_group()
    select.add_argument("--pairs", type=int, default=1, help="First N pairs (default 1)")
    select.add_argument("--case", help="One exact manifest id")
    parser.add_argument("--shots", type=int, choices=SHOT_OPTIONS, default=DEFAULT_SHOTS,
                        help="Repair examples per conversation (default: %(default)s)")
    parser.add_argument("--size", choices=REVISIONS, default="0.5B")
    parser.add_argument("--device", choices=("auto", "cpu", "mps"), default="auto")
    parser.add_argument("--max-new-tokens", type=int, default=1024)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--preview", action="store_true", help="Print messages only")
    mode.add_argument("--check", action="store_true", help="Check saved responses only")
    args = parser.parse_args()
    if args.max_new_tokens < 1:
        parser.error("--max-new-tokens must be positive")
    return args


def digest(value) -> str:
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def read_results(path: Path, run: str) -> dict:
    rows = {}
    if path.exists():
        with path.open(encoding="utf-8") as file:
            for line in file:
                row = json.loads(line)
                key = row["id"], row["language"]
                if key in rows or row["run"] != run:
                    raise ValueError(f"Duplicate or incompatible record {key} in {path}")
                if row["patch"] != extract_patch(row["raw"]):
                    raise ValueError(f"Patch does not match raw response for {key}")
                rows[key] = row
    return rows


def checkpoint(path: Path, rows: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    with temporary.open("w", encoding="utf-8") as file:
        for row in rows.values():
            print(json.dumps(row, ensure_ascii=False), file=file)
    temporary.replace(path)


def main():
    args = parse_args()
    requests = load_requests(args.pairs, args.case)
    chats = {r.key: messages(r, args.shots) for r in requests}
    if args.preview:
        for key, chat in chats.items():
            print(*key)
            for message in chat:
                print(f"[{message['role']}]\n{message['content']}\n")
        return

    mock = args.backend == "mock"
    settings = {
        "backend": args.backend,
        "model": "echo" if mock else f"Qwen/Qwen2.5-Coder-{args.size}-Instruct",
        "revision": None if mock else REVISIONS[args.size],
        "max_new_tokens": None if mock else args.max_new_tokens,
        "requested_device": None if mock else args.device,
    }
    # Hash the actual demonstration turns, independent of the selected cases.
    # Keep the original zero-shot ID so existing checkpoints can resume.
    if args.shots:
        prefixes = {lang: prompt_prefix(lang, args.shots) for lang in SYNTAX}
        run = digest([settings, args.shots, prefixes])
    else:
        run = digest([settings, SYSTEM, SYNTAX])
    folder = ROOT / "results" / ("mock" if mock else "local")
    name = "echo" if mock else f"qwen-{args.size.lower()}"
    if args.shots:
        name += f"-{args.shots}shot"
    path = folder / f"{name}-{run[:12]}.jsonl"
    print(f"Results: {path}")
    rows = read_results(path, run)
    pending = []
    for request in requests:
        key = request.key
        if key not in rows:
            pending.append(request)
            continue
        if rows[key]["input_sha256"] != digest(chats[key]):
            raise ValueError(f"Input changed for {key}. Move the old results aside.")
        if mock and rows[key]["raw"] != request.source:
            raise ValueError(f"Mock response does not match the input for {key}")

    print(f"{len(pending)} of {len(requests)} requests pending")
    if args.check and pending:
        raise SystemExit(f"Missing response for {pending[0].key}")

    if pending:
        model = None
        if not mock:
            model = LocalQwen(settings["model"], settings["revision"], args.device)
        device = model.device if model else "mock"
        versions = model.versions if model else {}
        if any(r["device"] != device or r["versions"] != versions for r in rows.values()):
            raise ValueError("Device or package versions changed. Move the old results aside.")

        for i, request in enumerate(pending, start=1):
            chat = chats[request.key]
            print(f"[{i}/{len(pending)}] {request.id} {request.language}", flush=True)
            reply = (
                Completion(request.source, "mock")
                if model is None
                else model.generate(chat, args.max_new_tokens)
            )
            rows[request.key] = {
                **settings,
                "shots": args.shots,
                "run": run,
                "id": request.id,
                "language": request.language,
                "input_sha256": digest(chat),
                "device": device,
                "versions": versions,
                **asdict(reply),
                "patch": extract_patch(reply.raw),
            }
            if not mock or i == len(pending):
                checkpoint(path, rows)

    selected = [rows[r.key] for r in requests]
    empty = sum(not row["patch"] for row in selected)
    truncated = sum(row["finish"] == "length" for row in selected)
    print(f"Saved: {len(selected)} selected responses, {empty} empty, {truncated} truncated")
    if args.check and (empty or truncated):
        raise SystemExit("Review empty or truncated responses before evaluation.")


if __name__ == "__main__":
    main()
