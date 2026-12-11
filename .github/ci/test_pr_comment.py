"""pr_comment.py: which comment the perf job edits."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import pr_comment  # noqa: E402


class LastOwnTests(unittest.TestCase):
    def comment(self, id_, login):
        return {"id": id_, "user": {"login": login}}

    def test_the_newest_of_the_bots_own(self):
        listed = [self.comment(1, "github-actions[bot]"), self.comment(2, "someone"),
                  self.comment(3, "github-actions[bot]"), self.comment(4, "zeronsh[bot]")]
        self.assertEqual(pr_comment.last_own(listed)["id"], 3)

    def test_none_when_it_never_commented(self):
        self.assertIsNone(pr_comment.last_own([self.comment(1, "someone"), {"id": 2, "user": None}]))
        self.assertIsNone(pr_comment.last_own([]))


if __name__ == "__main__":
    unittest.main()
