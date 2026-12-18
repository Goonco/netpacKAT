"""Exercise the Python → Rust → index path without inference or result files."""

import unittest

from .parse_results import make_index, verify_responses


class SemanticTests(unittest.TestCase):
    def test_policy_verdicts_and_counts(self):
        def typed(body):
            return f"packet P {{ port: bits[8] }} in let main : P = {body} in main"

        correct = {"netkat": "x0 == 1", "netpackat": typed("port ~ 8")}
        buggy = {"netkat": "0", "netpackat": typed("port ~ 7")}
        samples = [
            ("netkat", "x0 == 1 + x0 == 1", "equivalent"),
            ("netkat", "1", "different"),  # strict superset
            ("netkat", "x0 == 1 ; x1 == 1", "different"),  # strict subset
            ("netkat", "x0 == 1 ; x2 := 0", "different"),  # same guard, changed output
            ("netkat", "0 + 0", "same_as_buggy"),
            ("netkat", "no_policy", "desugar_error"),
            ("netkat", "", "parse_error"),
            ("netpackat", typed("port ~ 8 + port ~ 8"), "equivalent"),
            ("netpackat", typed("port ~ 8"), "equivalent"),
            ("netpackat", typed("missing ~ 8"), "type_error"),
            ("netpackat", "packet", "parse_error"),
        ]
        rows = [
            dict(run=str(i), language=lang, patch=patch, finish="stop",
                 exact_match=patch == correct[lang])
            for i, (lang, patch, _) in enumerate(samples)
        ]
        case = dict(id="test", seed="test", chain=1, order=1, mutations=[{"kind": "test"}],
                    correct=correct, buggy=buggy, responses=rows)
        cases = {"test": case}
        runs = [dict(run=r["run"], model="test") for r in rows]
        verify_responses(cases)
        for row, (_, _, status) in zip(rows, samples):
            with self.subTest(patch=row["patch"]):
                self.assertEqual(row["verification"]["status"], status)
                self.assertEqual(row["semantic_match"], status == "equivalent")
                if status.endswith("_error"):
                    self.assertTrue(row["verification"]["message"])
        index = make_index(cases, runs)
        self.assertEqual(index["counts"]["correct"], 3)
        self.assertEqual(index["counts"]["wrong"], len(samples) - 3)
        self.assertEqual(index["counts"]["missing"], len(samples))
        self.assertEqual(index["counts"]["exact_match"], 1)
        self.assertEqual(index["counts"]["semantic_only"], 2)
        self.assertEqual(index["summary"]["test"]["netkat"]["correct"], 1)
        self.assertEqual(index["summary"]["test"]["netpackat"]["correct"], 2)
