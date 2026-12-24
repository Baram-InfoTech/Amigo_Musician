"""README 생성 결과와 번역 오류가 실제로 거부되는지 확인한다."""
import json
from pathlib import Path
import re
import runpy
import sys
import unittest
from urllib.parse import urlsplit

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
import readme_pages as pages


class ReadmeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build = runpy.run_path(str(TOOLS / "build-guide.py"))
        terms = build["guide_terms"]()
        cls.languages = terms["languages"]
        cls.songs = build["song_catalog"](cls.languages)
        pack = build["handbook_catalog"](terms, cls.songs)
        cls.version = build["VERSION"]
        cls.docs = dict(pages.readmes(pack, cls.songs, cls.version, build["VIDEOS"]))
        cls.rows = pages.catalogs(cls.languages)
        cls.rtl = pack["rtl"]

    def test_missing_or_broken_translation(self):
        for key, value in [
            ("delete", None), ("intro", " "), ("record", "Test"),
            ("confirm", "{approve} {approve}"), ("channels", self.rows["en"]["channels"]),
            ("silent", self.rows["ko"]["silent"]), ("windows", "Windows"),
            ("beat", self.rows["ja"]["beat"].replace("13", "12", 1)),
            ("file", "[link](https://example.com)"), ("file", "{bogus}"),
        ]:
            with self.subTest(key=key, value=value):
                rows = {**self.rows, "ja": self.rows["ja"].copy()}
                if value is None:
                    del rows["ja"][key]
                else:
                    rows["ja"][key] = value
                with self.assertRaisesRegex(ValueError, "ja"):
                    pages.validate(rows)
        with self.assertRaises(ValueError):
            json.loads('{"file":"a","file":"b"}', object_pairs_hook=pages.unique)

    def test_same_full_document(self):
        source = self.docs["README.md"]
        index = self.docs["docs/readme/README.md"]
        self.assertEqual(len(self.languages), 26)
        self.assertEqual(len(self.docs), len(self.languages) + 1)
        self.assertEqual(set(self.docs), {
            p.relative_to(pages.ROOT).as_posix() for p in (pages.ROOT / "docs/readme").glob("*.md")
        } | {"README.md", "README.en.md"})
        for code, name in self.languages:
            with self.subTest(locale=code):
                doc = self.docs[pages.path_for(code)]
                self.assertIn(f"[{name}](", index)
                self.assertIn(f" · {self.version}\n", doc)
                self.assertIn(f"Amigo-Player-{self.version}-x86_64.AppImage", doc)
                self.assertEqual(re.findall(r"^#+ ", doc, re.M), re.findall(r"^#+ ", source, re.M))
                self.assertEqual(re.findall(r"^(\d+)\. ", doc, re.M),
                                 list("12345678") + list("123456") + list("1234"))
                self.assertEqual(re.findall(r"```sh.*?```", doc, re.S),
                                 re.findall(r"```sh.*?```", source, re.S))
                self.assertEqual(doc.count("<picture>"), 2)
                self.assertEqual(doc.count("!["), 1)
                self.assertEqual(doc.count('<div dir="rtl">'), int(code in self.rtl))
                self.assertNotRegex(doc, r"[\u202a-\u202e\u2066-\u2069]|\{\w+\}")
                if code != "ko":
                    self.assertNotRegex(re.sub(r"\]\([^)]+\)", "", doc.replace("[한국어]", "")), "[가-힣]")
                for key in ("intro", "delete", "lock", "download", "terms"):
                    self.assertIn(self.rows[code][key], doc)
                for filename in self.songs["titles"]:
                    self.assertIn("samples/modules/" + filename, doc)
                    self.assertIn(self.songs["locales"][code][filename], doc)
                for literal in ("[ACE Music](https://acemusic.ai)", "my-first-take.amm",
                                "my-first-take.amr", "my-first-take.wav", "Ctrl+Z", "Ctrl+Y",
                                "Q=C4", "Bell keys", "SF2", "SF3", "HPSS", "SHA-256", "PDF"):
                    self.assertIn(literal, doc)
                for section in range(1, 10):
                    self.assertIn(f"index.html?lang={code}#learn-{section})", doc)
                for section in range(1, 4):
                    self.assertIn(f"index.html?lang={code}#studio-{section})", doc)
                for page in ("index", "tutorial"):
                    self.assertIn(f"{pages.SITE}{page}.html?lang={code}", doc)

    def test_links_images_and_anchors(self):
        # README와 하위 디렉터리는 깊이가 다르다. 상대 경로와 사용자 지정 앵커를 모두 검사한다.
        for filename, doc in self.docs.items():
            here = pages.ROOT / filename
            links = re.findall(r'\]\(([^)]+)\)|(?:src|srcset|href)="([^"]+)"', doc)
            for md, html in links:
                with self.subTest(file=filename, target=md or html):
                    url = urlsplit(md or html)
                    if url.scheme:
                        self.assertEqual(url.scheme, "https")
                        continue
                    dest = (here.parent / url.path).resolve() if url.path else here
                    self.assertTrue(dest.is_relative_to(pages.ROOT) and dest.is_file())
                    if url.fragment:
                        if dest == here:
                            self.assertIn(f'<a name="{url.fragment}">', doc)
                        else:
                            headings = re.findall(r"^#+ (.+)$", dest.read_text(), re.M)
                            self.assertIn(url.fragment, [h.lower().replace(" ", "-") for h in headings])


if __name__ == "__main__":
    unittest.main()
