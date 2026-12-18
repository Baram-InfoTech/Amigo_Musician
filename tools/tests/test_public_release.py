"""공개 페이지와 패키지의 연락처가 배포 환경에서만 들어가는지 확인한다."""
import base64
import hashlib
import json
import zipfile
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from urllib.robotparser import RobotFileParser
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[2]


sys.path.insert(0, str(ROOT / "tools"))
import public_source


class PublicReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)
        self.env = {k: v for k, v in os.environ.items()
                    if k not in ("AMIGO_SUPPORT_EMAIL", "AMIGO_STORE_EMAIL")}

    def tool(self, name, *args, check=True):
        return subprocess.run([sys.executable, ROOT / "tools" / name, *args],
                              env=self.env, check=check, capture_output=True, text=True)

    def test_project_robots_and_publication(self):
        path = self.path / "robots.txt"
        self.tool("build-guide.py", "--organization-robots", path)
        rules = RobotFileParser()
        rules.parse(path.read_text().splitlines())
        self.assertTrue(rules.can_fetch("Googlebot", "/Amigo_Musician/privacy.html"))
        self.assertFalse(rules.can_fetch("Googlebot", "/Amigo_Musician/examples/song.amm"))
        self.assertFalse(rules.can_fetch("Unknown", "/Amigo_Musician/index.html"))
        self.assertTrue(rules.can_fetch("Unknown", "/other/index.html"))
        result = self.tool("build-guide.py", "--publish", "--output", self.path, check=False)
        self.assertIn("Public support contact required", result.stderr)

    def test_pages_links_and_reviewed_policy(self):
        self.env["AMIGO_SUPPORT_EMAIL"] = "support@example.org"
        self.tool("build-guide.py", "--publish", "--output", self.path)
        site = "https://baram-infotech.github.io/Amigo_Musician/"
        links = json.loads((ROOT / "android/assets/about/catalog.json").read_text())["links"]
        for name in ("index.html", "tutorial.html", "instruments.html", "privacy.html"):
            self.assertTrue((self.path / name).is_file())
            self.assertIn(site + ("" if name == "index.html" else name), [link["url"] for link in links])
            for lang, readme in (("ko", "README.md"), ("en", "README.en.md")):
                text = (ROOT / readme).read_text()
                self.assertIn(f"]({site}{name}?lang={lang}", text)
                self.assertNotIn(f"](docs/guide/{name}", text)
        policy = (self.path / "privacy.html").read_text()
        self.assertNotIn("Draft for review", policy)
        self.assertIn("30일 이내", policy)
        self.assertIn("within 30 days", policy)

    def test_source_export_is_fail_closed(self):
        archive = self.path / "source.zip"
        digest = hashlib.sha256(b"song").hexdigest()
        for name, data in (("demo.amm", b"changed"), ("unreviewed.ami", b"song"),
                           ("docs/distribution.md", b""), ("AGENTS.md", b""),
                           (".private/key", b""), ("dist/example", b""),
                           ("tools/.token", b""), ("demo.apk", b""),
                           ("inquiry.eml", b""), (".cache/weights", b""),
                           ("model.safetensors", b""), ("docs/ace-review.md", b""),
                           ("README.md", b"--features ace-flash"),
                           ("docs/guide/index.html", b"ACEMUSIC.AI"),
                           ("packaging/store.txt", b"AMIGO_ACE_LEGO"),
                           ("README", b"-----BEGIN " + b"PRIVATE KEY-----")):
            with self.subTest(name=name):
                with zipfile.ZipFile(archive, "w") as bundle:
                    bundle.writestr(public_source.LOCK, digest + "  demo.amm")
                    if name != "demo.amm":
                        bundle.writestr("demo.amm", b"song")
                    bundle.writestr(name, data)
                with self.assertRaises(ValueError):
                    public_source.validate(archive)

    @unittest.skipUnless(sys.platform.startswith("linux"), "Linux desktop packaging")
    def test_desktop_package_isolation(self):
        env = {k: v for k, v in self.env.items()
               if k not in ("AMIGO_ACE_FLASH", "AMIGO_ACE_LEGO", "AMIGO_FLATPAK_PROFILE")}
        env["AMIGO_DIST_DIR"] = str(self.path / "release")
        binary = self.path / "musician"
        script = '''set -eu
source tools/desktop-features.sh
printf '%s\\n' "$dist" "${amigo_features[@]}"
check_musician_build "$1"
'''
        modes = [
            ({}, b"standard", None),
            ({"AMIGO_ACE_LEGO": "1"}, b"AMIGO_LEGO_HOME", "ace-lego"),
            ({"AMIGO_ACE_FLASH": "1"}, b"ACEMUSIC_HOST\\0AMIGO_LEGO_HOME", "ace-flash"),
        ]
        def check(flags):
            return subprocess.run(["bash", "-c", script, "test", binary], cwd=ROOT,
                                  env=env | flags, capture_output=True, text=True)

        for flags, _, feature in modes:
            for _, content, built in modes:
                with self.subTest(feature=feature, built=built):
                    binary.write_bytes(content)
                    result = check(flags)
                    self.assertEqual(result.returncode == 0, built == feature)
                    dest = ROOT / "build/local-packages" / feature if feature else self.path / "release"
                    args = ["--features", feature] if feature else []
                    self.assertEqual(result.stdout.splitlines(), [str(dest), "--no-default-features", *args])
            if feature:
                self.assertEqual(check(flags | {"AMIGO_FLATPAK_PROFILE": "store"}).returncode, 2)
        self.assertEqual(check({"AMIGO_ACE_FLASH": "yes"}).returncode, 2)

    def test_guide_release_and_rebuild(self):
        support = "reader@example.org"
        store = "publisher@example.org"
        self.env.update(AMIGO_SUPPORT_EMAIL=support, AMIGO_STORE_EMAIL=store)
        self.tool("build-guide.py", "--output", self.path)
        policy = RobotFileParser()
        policy.parse((self.path / "robots.txt").read_text().splitlines())
        for agent in ("Googlebot", "bingbot", "Yeti", "DuckDuckBot", "Qwantbot",
                      "MojeekBot", "Baiduspider", "YandexBot"):
            for page in ("index.html", "tutorial.html", "instruments.html", "guide.js", "guide.css"):
                self.assertTrue(policy.can_fetch(agent, "/" + page), (agent, page))
            for download in ("examples/first-light.amm", "samples/modules/switchyard-at-dawn.amm",
                             "samples/modules/parallax-postcard.amm"):
                self.assertFalse(policy.can_fetch(agent, "/" + download), (agent, download))
        for agent in ("GPTBot", "UnknownBot"):
            self.assertFalse(policy.can_fetch(agent, "/index.html"))
        encoded = base64.b64encode(support.encode()).decode()
        for name in ("index.html", "tutorial.html", "privacy.html"):
            html = (self.path / name).read_text()
            self.assertIn(f'data-contact="{encoded}"', html)
            self.assertNotIn(support, html)
            self.assertNotIn(store, html)
        self.env.pop("AMIGO_SUPPORT_EMAIL")
        self.tool("build-guide.py", "--output", self.path)
        for name in ("index.html", "tutorial.html", "privacy.html"):
            self.assertIn('data-contact=""', (self.path / name).read_text())

    def test_public_preset_catalog(self):
        self.tool("build-guide.py", "--output", self.path)
        html = (self.path / "instruments.html").read_text()
        start = '<script type="application/json" id="presets">'
        banks = json.loads(html.split(start)[1].split("</script>")[0])
        self.assertEqual({b["file"] for b in banks},
                         {"ArcadeBand.ami", "first-light.ami", "Amigo-Tracker-Originals.ami"})
        for b in banks:
            self.assertEqual((self.path / b["path"]).stat().st_size, b["size"])
        self.assertNotIn("studio-catalog", (self.path / "index.html").read_text())
        self.assertNotIn("AmigoMusician.mp4", (self.path / "index.html").read_text())
        for b in banks:
            for name, family, techniques, ranges in b["rows"]:
                self.assertTrue(name and family and techniques and all(ranges))
                self.assertIn(len(ranges), (1, len(techniques)))
        self.assertFalse(list(self.path.glob("*-Studio.ami")))

    def test_package_contacts(self):
        tool = "release_contacts.py"
        catalog = self.path / "catalog.json"
        self.assertNotEqual(self.tool(tool, "deb-maintainer", check=False).returncode, 0)
        self.tool(tool, "android-catalog", catalog)
        self.assertNotIn("contact_email", json.loads(catalog.read_text())["developer"])
        self.env.update(AMIGO_SUPPORT_EMAIL="reader@example.org", AMIGO_STORE_EMAIL="store@example.org")
        self.assertEqual(self.tool(tool, "deb-maintainer").stdout.strip(), self.env["AMIGO_SUPPORT_EMAIL"])
        self.tool(tool, "android-catalog", catalog)
        self.assertEqual(json.loads(catalog.read_text())["developer"]["contact_email"], self.env["AMIGO_SUPPORT_EMAIL"])
        self.assertNotIn(self.env["AMIGO_STORE_EMAIL"], catalog.read_text())
        meta = self.path / "meta.xml"
        meta.write_bytes((ROOT / "packaging/linux/studio.amigo.Musician.metainfo.xml").read_bytes())
        self.tool(tool, "appstream", meta)
        self.assertEqual(ElementTree.parse(meta).findtext("update_contact"), self.env["AMIGO_SUPPORT_EMAIL"])
        self.assertNotIn(self.env["AMIGO_STORE_EMAIL"], meta.read_text())
        self.env["AMIGO_SUPPORT_EMAIL"] += "\nInvalid: header"
        self.assertNotEqual(self.tool(tool, "deb-maintainer", check=False).returncode, 0)
