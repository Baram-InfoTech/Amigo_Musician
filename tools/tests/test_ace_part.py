import sys
from pathlib import Path
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_part as part


class CountermelodyTests(unittest.TestCase):
    def test_selected_beats_clip_held_notes_and_exclude_neighbors(self):
        notes = [(0, 4, 38), (3, 7, 60), (5, 2, 64), (8, 4, 42)]
        excerpt = part.region_harmony(notes, [4, 8])
        self.assertEqual(excerpt, part.harmony([(4, 4, 60), (5, 2, 64)]))
        self.assertEqual(part.region_harmony(notes, None), part.harmony(notes))
        with self.assertRaises(ValueError):
            part.region_harmony(notes, [12, 14])

    def test_chords_and_pickup_change_the_result(self):
        for root in (48, 50):
            analysis = part.harmony([(.25, 8, root+d) for d in (0, 4, 7)])
            voice = [dict(at=i/2, len=1., key=71+i, strength=.9) for i in range(8)]
            result = part.arrange(voice, analysis, 72, True)
            self.assertEqual(len(result), 8)
            for n in result:
                self.assertIn((n["key"]-root) % 12, (0,4,7))
                self.assertGreaterEqual((n["at"]-.25) % 4, 2)
                self.assertLessEqual(n["at"]+n["len"],8.25)
            for a,b in zip(result,result[1:]):
                self.assertLessEqual(a["at"]+a["len"], b["at"])

    def test_silent_windows_and_no_input(self):
        analysis = part.harmony([(0,2,60),(6,2,67)])
        voice = [dict(at=i, len=.9, key=70, strength=.8) for i in range(4)]
        self.assertEqual([n["at"] for n in part.arrange(voice,analysis,72,False)], [0,1,6,7])
        with self.assertRaises(ValueError):
            part.harmony([])

    @patch("ace_part.time.sleep")
    @patch("ace_part.request")
    def test_only_final_score_from_requested_session(self, request, sleep):
        request.side_effect = [
            {"id":"my-session"},
            {"events":[{"event":"abc","seq":3,"text":"partial"}],"status":"running"},
            {"events":[{"event":"abc_final","seq":5,"text":"complete"}],"status":"done"},
        ]
        created = []
        self.assertEqual(part.compose({"abc":True}, created), "complete")
        self.assertEqual(created, ["my-session"])
        request.assert_called_with("/my-session/events?since=3")


    @patch("ace_part.time.sleep")
    @patch("ace_part.request")
    def test_flash_score_only_drains_all_pages(self, request, sleep):
        request.side_effect = [
            {"id": "score"},
            {"events": [{"event": "abc", "seq": 99, "text": "first"}], "status": "complete"},
            {"events": [{"event": "abc", "seq": 100, "text": "last"}], "status": "complete"},
            {"events": [], "status": "complete"},
        ]
        self.assertEqual(part.compose({"abc": True, "music": False}), "last")
        request.assert_called_with("/score/events?since=100")


if __name__ == "__main__":
    unittest.main()
