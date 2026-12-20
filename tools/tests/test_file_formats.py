"""배포되는 샘플과 문서가 공개 파일 규격을 지키는지 확인한다."""
import json
from pathlib import Path
import subprocess
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]


class FormatTests(unittest.TestCase):
    def test_playlist(self):
        folder = ROOT / "examples"
        manifest = json.loads((folder / "listen.aml").read_bytes())
        self.assertEqual(manifest["version"], 1)
        self.assertTrue(manifest["paths"])
        for path in manifest["paths"]:
            self.assertFalse(Path(path).is_absolute())
            self.assertTrue((folder / path).is_file(), path)
            self.assertNotEqual(Path(path).suffix.lower(), ".aml")

    @unittest.skipUnless(hasattr(zipfile, "ZIP_ZSTANDARD"), "Requires Python 3.14+")
    def test_distributed_archives(self):
        # 로컬 악기 라이브러리와 빌드 결과는 검사 대상에 넣지 않는다.
        if not (ROOT / ".git").exists():
            self.skipTest("Requires a Git checkout")
        names = subprocess.check_output(
            ["git", "ls-files", "-z", "*.amm", "*.ami"], cwd=ROOT
        ).decode().strip("\0").split("\0")
        for path in names:
            with self.subTest(path=path), zipfile.ZipFile(ROOT / path) as archive:
                self.check_manifest(archive, Path(path).suffix)

    def check_manifest(self, archive, suffix):
        songs = ("song.json", "performance.json")
        keys = [n for n in archive.namelist() if n in (*songs, "instruments.json")]
        self.assertEqual(len(keys), 1)
        key = keys[0]
        self.assertEqual(key in songs, suffix == ".amm")
        self.assertEqual(archive.getinfo(key).compress_type, zipfile.ZIP_ZSTANDARD)
        data = json.loads(archive.read(key))
        self.assertIs(type(data["version"]), int)
        self.assertEqual(data["version"], 1)
        if key == "performance.json":
            self.assertEqual(archive.namelist(), [key])
            return
        for i, sample in enumerate(data["samples"]):
            frames = sample["frames"]
            self.assertIs(type(frames), int)
            self.assertGreaterEqual(frames, 0)
            if "pcm_ref" in sample:
                owner = sample["pcm_ref"]
                self.assertIs(type(owner), int)
                self.assertTrue(0 <= owner < i)
                original = data["samples"][owner]
                self.assertNotIn("pcm_ref", original)
                for field in ("codec", "frames", "format", "channels", "rate"):
                    self.assertEqual(original[field], sample[field])
                self.assertNotIn(f"samples/{i}.pcm", archive.NameToInfo)
                self.assertNotIn(f"samples/{i}.flac", archive.NameToInfo)
                continue
            if sample["codec"] == "flac":
                info = archive.getinfo(f"samples/{i}.flac")
                self.assertEqual(info.compress_type, zipfile.ZIP_STORED)
                with archive.open(info) as stream:
                    self.assertEqual(stream.read(4), b"fLaC")
            else:
                self.assertEqual(sample["codec"], "zstd")
                info = archive.getinfo(f"samples/{i}.pcm")
                self.assertEqual(info.compress_type, zipfile.ZIP_ZSTANDARD)
                width = {"I16": 2, "F32": 4}[sample["format"]]
                self.assertEqual(info.file_size, frames * sample["channels"] * width)
