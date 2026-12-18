"""Shared repair instructions and paired demonstrations for both languages."""

from .dataset import Request


SYSTEM = """Repair the given network policy to satisfy the specification.
Return the complete program in the same language, without Markdown or explanation.
Preserve the packet layout. Restore missing tests or branches when needed.
Check the final policy body, including any repeated expressions.
Use f ~ v for a test, f := v for an assignment, ! for predicate negation,
; for sequence, + for union, 0 for drop, and 1 for identity.
Sequence binds more tightly than union. Keep the final policy name."""

SYNTAX = {
    "netkat": (
        "In NetKAT, 'let name = policy in ...' defines a policy. "
        "'let f = &x[a..b] in ...' names bits a through b-1. "
        "Use absolute bit offsets from the start of the packet. "
        "Restore missing aliases if needed."
    ),
    "netpackat": (
        "In NetPacKAT, 'let name : PacketType = policy in ...' defines a policy. "
        "Keep the packet declarations. A<B> places B after A, while A & B "
        "overlays two layouts at bit zero. Use (p as A<B>) to apply a B "
        "policy p inside A<B>."
    ),
}


# Synthetic examples only. Each pair has the same specification, bug and
# repair in both languages. Never look up a demonstration in the evaluation set.
EXAMPLES = (
    # ReplaceConstant: the test is repeated in the lowered NetKAT main body.
    (
        "The first two bytes are channel and lane. Accept only channel 17, "
        "set lane to 4 and preserve all other fields. Drop all other packets.",
        {
            "netkat": (
                """(let channel_0_8 = &x[0..8] in
(let selected = channel_0_8 ~ 19 in
(let lane_8_16 = &x[8..16] in
(let main = (channel_0_8 ~ 19 ; lane_8_16 := 4) in main))))""",
                """(let channel_0_8 = &x[0..8] in
(let selected = channel_0_8 ~ 17 in
(let lane_8_16 = &x[8..16] in
(let main = (channel_0_8 ~ 17 ; lane_8_16 := 4) in main))))""",
            ),
            "netpackat": (
                """packet Frame {
  channel: bits[8]
  lane: bits[8]
} in
let selected : Frame = channel ~ 19 in
let main : Frame = selected ; lane := 4 in
main""",
                """packet Frame {
  channel: bits[8]
  lane: bits[8]
} in
let selected : Frame = channel ~ 17 in
let main : Frame = selected ; lane := 4 in
main""",
            ),
        },
    ),
    # RemoveGuard: restore the outer field test and its NetKAT alias.
    (
        "A one-byte envelope kind precedes a one-byte stamp code. Pass a packet "
        "unchanged only when kind is 6 and code is 42. Drop everything else.",
        {
            "netkat": (
                """(let code_0_8 = &x[0..8] in
(let accepted = code_0_8 ~ 42 in
(let code_8_16 = &x[8..16] in
(let main = code_8_16 ~ 42 in main))))""",
                """(let code_0_8 = &x[0..8] in
(let accepted = code_0_8 ~ 42 in
(let kind_0_8 = &x[0..8] in
(let code_8_16 = &x[8..16] in
(let main = (kind_0_8 ~ 6 ; code_8_16 ~ 42) in main)))))""",
            ),
            "netpackat": (
                """packet Envelope {
  kind: bits[8]
} in
packet Stamp {
  code: bits[8]
} in
let accepted : Stamp = code ~ 42 in
let main : Envelope<Stamp> = accepted as Envelope<Stamp> in
main""",
                """packet Envelope {
  kind: bits[8]
} in
packet Stamp {
  code: bits[8]
} in
let accepted : Stamp = code ~ 42 in
let main : Envelope<Stamp> = kind ~ 6 ; accepted as Envelope<Stamp> in
main""",
            ),
        },
    ),
    # RemoveBranch: recover a second guarded assignment.
    (
        "The first byte identifies a zone and the second byte selects a queue. "
        "Send zone 2 to queue 6 and zone 5 to queue 9. Change only the queue. "
        "Drop packets from every other zone.",
        {
            "netkat": (
                """(let zone_0_8 = &x[0..8] in
(let queue_8_16 = &x[8..16] in
(let main = (zone_0_8 ~ 2 ; queue_8_16 := 6) in main)))""",
                """(let zone_0_8 = &x[0..8] in
(let queue_8_16 = &x[8..16] in
(let main = ((zone_0_8 ~ 2 ; queue_8_16 := 6) + (zone_0_8 ~ 5 ; queue_8_16 := 9)) in main)))""",
            ),
            "netpackat": (
                """packet Ticket {
  zone: bits[8]
  queue: bits[8]
} in
let main : Ticket = zone ~ 2 ; queue := 6 in
main""",
                """packet Ticket {
  zone: bits[8]
  queue: bits[8]
} in
let main : Ticket = (zone ~ 2 ; queue := 6) + (zone ~ 5 ; queue := 9) in
main""",
            ),
        },
    ),
)

DEFAULT_SHOTS = len(EXAMPLES)
SHOT_OPTIONS = (0, DEFAULT_SHOTS)


def user_message(specification: str, source: str) -> dict[str, str]:
    return {"role": "user", "content": f"Specification:\n{specification}\n\nPolicy:\n{source}"}


def prompt_prefix(language: str, shots: int) -> list[dict[str, str]]:
    if shots not in SHOT_OPTIONS:
        raise ValueError(f"Expected one of {SHOT_OPTIONS} shots, got {shots}")
    chat = [{"role": "system", "content": SYSTEM + "\n" + SYNTAX[language]}]
    for specification, programs in EXAMPLES[:shots]:
        buggy, repaired = programs[language]
        chat.append(user_message(specification, buggy))
        chat.append({"role": "assistant", "content": repaired})
    return chat


def messages(request: Request, shots: int = DEFAULT_SHOTS) -> list[dict[str, str]]:
    chat = prompt_prefix(request.language, shots)
    chat.append(user_message(request.specification, request.source))
    return chat


def extract_patch(raw: str) -> str:
    """Strip a single enclosing code fence, leaving ambiguous replies intact."""
    text = raw.strip()
    lines = text.splitlines()
    if (
        len(lines) >= 2
        and lines[0].startswith("```")
        and lines[-1].strip() == "```"
        and text.count("```") == 2
    ):
        return "\n".join(lines[1:-1]).strip()
    return text
