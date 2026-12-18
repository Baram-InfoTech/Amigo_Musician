import json
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_cleanup


class CleanupTests(unittest.TestCase):
    @patch("ace_cleanup.http.client.HTTPConnection")
    def test_only_named_song_on_local_service(self, connection):
        response = connection.return_value.getresponse.return_value
        response.status = 200
        response.read.return_value = b'{"playlists":[],"workspaces":[]}'
        with self.assertRaises(ValueError):
            ace_cleanup.remove("../not-an-id")
        connection.assert_not_called()
        song = "a" * 32
        ace_cleanup.remove(song)
        connection.assert_called_once_with("127.0.0.1", 23765, timeout=5)
        method, path, data, _ = connection.return_value.request.call_args.args
        self.assertEqual((method, path), ("POST", "/api/library"))
        self.assertEqual(json.loads(data), {"id": song, "action": "delete_song"})
        response.status = 503
        with self.assertRaises(ValueError):
            ace_cleanup.remove(song)
        self.assertEqual(connection.return_value.close.call_count, 2)
