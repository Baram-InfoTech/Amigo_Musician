"""Actions 원본 ZIP의 파일 충돌, 누락 및 경로 이탈을 검사한다."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from unpack_build import unpack


class UnpackBuildTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "inputs"
        self.out = self.root / "out"
        self.add_archive("one", "a.zip")

    def add_archive(self, group, name):
        directory = self.source / group
        directory.mkdir(parents=True)
        with zipfile.ZipFile(directory / "artifact", "w") as z:
            z.writestr(name, b"package bytes")

    def test_flat_output(self):
        self.add_archive("two", "b.apk")
        unpack(self.source, self.out, ["a.zip", "b.apk"])
        for name in ["a.zip", "b.apk"]:
            self.assertEqual((self.out / name).read_bytes(), b"package bytes")

    def test_duplicate(self):
        self.add_archive("two", "a.zip")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            unpack(self.source, self.out, ["a.zip"])

    def test_missing(self):
        with self.assertRaisesRegex(ValueError, "Missing"):
            unpack(self.source, self.out, ["a.zip", "b.apk"])

    def test_unexpected_path(self):
        self.add_archive("two", "../b.apk")
        with self.assertRaisesRegex(ValueError, "Unexpected"):
            unpack(self.source, self.out, ["a.zip", "b.apk"])
        self.assertFalse((self.root / "b.apk").exists())
