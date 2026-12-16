from configparser import ConfigParser
import importlib.util
from pathlib import Path
import re
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("associations", ROOT / "tools/file_associations.py")
fa = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fa)


class FileAssociations(unittest.TestCase):
    def test_player_accepts_download_ids_and_checks_the_display_name(self):
        root = ET.parse(ROOT / "android/AndroidManifest.xml")
        ns = "{http://schemas.android.com/apk/res/android}"
        player = next(a for a in root.iter("activity") if a.get(ns+"name") == ".PlayerActivity")
        binary = {"application/octet-stream", "application/unknown", "application/x-unknown", "binary/octet-stream"}
        archives = {"application/zip", "application/x-zip-compressed"}
        providers = {"downloads", "com.android.providers.downloads.documents", "media",
                     "com.android.providers.media.documents", "com.sec.android.app.myfiles",
                     "com.sec.android.app.myfiles.FileProvider", "com.google.android.apps.nbu.files.provider"}
        seen = set()
        for intent in player.findall("intent-filter"):
            actions = {a.get(ns+"name") for a in intent.findall("action")}
            data = intent.findall("data")
            types = {d.get(ns+"mimeType") for d in data} - {None}
            schemes = {d.get(ns+"scheme") for d in data} - {None}
            if "android.intent.action.SEND" in actions:
                self.assertIn("android.intent.action.SEND_MULTIPLE", actions)
                self.assertFalse(schemes)
                self.assertEqual(types, binary | archives | set(fa.mimes("player")))
                seen.add("share")
                continue
            if "android.intent.action.VIEW" not in actions:
                continue
            self.assertEqual(schemes, {"content"})
            self.assertIn("android.intent.category.BROWSABLE", {c.get(ns+"name") for c in intent.findall("category")})
            hosts = {d.get(ns+"host") for d in data} - {None}
            suffixes = {d.get(ns+"pathSuffix") for d in data} - {None}
            if types == binary:
                self.assertFalse(hosts or suffixes)
                seen.add("binary")
            elif types == {"*/*"} or (not types and suffixes):
                self.assertEqual(suffixes, {".amm", ".AMM", ".aml", ".AML"})
                self.assertEqual(hosts, {"*"})
                seen.add("named" if types else "named-untyped")
            elif not suffixes and (not types or archives.intersection(types)):
                self.assertEqual(hosts, providers)
                self.assertIn(types, (archives, set()))
                seen.add("id" if types else "id-untyped")
        self.assertEqual(seen, {"share", "binary", "named", "named-untyped", "id", "id-untyped"})
        res = ET.parse(ROOT / "android/res/values/player_files.xml")
        self.assertEqual(res.findtext("string[@name='player_extensions']").split(), fa.extensions("player"))
        self.assertEqual(res.findtext("string[@name='player_mimes']").split(), fa.mimes("player"))

    def test_roles_and_extensions(self):
        exts = [ext for _, _, *exts in fa.ROWS for ext in exts]
        self.assertEqual(len(set(exts)), len(exts))
        studio, player, instrument = map(lambda app: set(fa.extensions(app)), fa.GROUPS)
        self.assertEqual(studio & player, {"amm", "mid", "midi", "it", "xm", "s3m", "mod"})
        self.assertEqual(studio & instrument, {"ami"})
        self.assertFalse(player & instrument)
        self.assertTrue({"sf2", "sf3", "sfz", "xml", "musicxml", "wav", "flac"} <= studio)

    def test_shell_verbs_use_the_correct_executable(self):
        root = ET.fromstring(fa.windows((ROOT / "packaging/windows/amigo-musician.wxs").read_text()))
        rows = {(r.get("Key"), r.get("Name")): r.get("Value") for r in root.findall(".//{*}RegistryValue")}
        for app, exe, verb in [("musician", "StudioExe", "edit"), ("player", "PlayerExe", "play"),
                               ("instrument", "InstrumentExe", "open")]:
            caps = rows[(r"Software\RegisteredApplications", "Amigo " + fa.NAMES[app])]
            for ext in fa.extensions(app):
                prog = rows[(caps + r"\FileAssociations", "." + ext)]
                self.assertIn((rf"Software\Classes\.{ext}\OpenWithProgids", prog), rows)
                if app != "instrument" and ext != "amm":
                    key = rf"Software\Classes\SystemFileAssociations\.{ext}\shell\Amigo.{verb}"
                    label = 204 if app == "player" else 205
                    self.assertEqual(rows[(key, "MUIVerb")], f"@[#{exe}],-{label}")
                for action in ("open", verb):
                    self.assertEqual(rows[(rf"Software\Classes\{prog}\shell\{action}\command", None)],
                                     f'"[#{exe}]" "%1"')
                if app == "player":
                    edit = rows.get((rf"Software\Classes\{prog}\shell\edit\command", None))
                    self.assertEqual(edit, '"[#StudioExe]" "%1"' if ext in fa.extensions("musician") else None)
        self.assertFalse(any("UserChoice" in key for key, _ in rows))

    def test_windows_menu_languages(self):
        # 한국어 문자열이 있어도 영어가 언어 중립으로 등록되면 한국어가 가려질 수 있다.
        for app, expected in [
            ("player", {
                "0x09": {201: "Open in Amigo Player", 202: "Add to Amigo Player playlist",
                         204: "Play with Amigo Player"},
                "0x12": {201: "아미고 플레이어에서 열기", 202: "아미고 플레이어의 재생목록에 추가하기",
                         204: "아미고 플레이어에서 재생하기"},
            }),
            ("musician", {
                "0x09": {203: "Edit in Amigo Musician", 205: "Edit with Amigo Musician"},
                "0x12": {203: "아미고 뮤지션에서 편집하기", 205: "아미고 뮤지션에서 편집하기"},
            }),
        ]:
            rc = (ROOT / f"packaging/windows/amigo-{app}.rc").read_text(encoding="utf-8")
            tables = {}
            for block in re.split(r"(?m)^LANGUAGE\s+", rc)[1:]:
                language, body = block.split("\n", 1)
                tables[language] = {int(i): s for i, s in re.findall(r'(\d+)\s+"([^"]+)"', body)}
            self.assertEqual(tables, {lang + ", 1": strings for lang, strings in expected.items()})

    def test_amm_context_menu_commands(self):
        root = ET.fromstring(fa.windows((ROOT / "packaging/windows/amigo-musician.wxs").read_text()))
        rows = {(r.get("Key"), r.get("Name")): r.get("Value") for r in root.findall(".//{*}RegistryValue")}
        verbs = [
            ("AmigoOpen", "play", "amigo-player", "PlayerExe", 201, "아미고 플레이어에서 열기"),
            ("AmigoEnqueue", "enqueue", "amigo-player", "PlayerExe", 202, "아미고 플레이어의 재생목록에 추가하기"),
            ("AmigoEdit", "edit", "amigo-musician", "StudioExe", 203, "아미고 뮤지션에서 편집하기"),
        ]
        for action, verb, app, exe, label, name in verbs:
            key = rf"Software\Classes\SystemFileAssociations\.amm\shell\Amigo.{verb}"
            option = " --enqueue" if verb == "enqueue" else ""
            self.assertEqual(rows[(key + r"\command", None)], f'"[#{exe}]"{option} "%1"')
            self.assertEqual(rows[(key, "MUIVerb")], f"@[#{exe}],-{label}")
        self.assertEqual(sum(key.endswith(r"\Amigo.enqueue\command") for key, _ in rows), 1)
        for suffix in ("", "-flatpak"):
            menu = ConfigParser(interpolation=None)
            menu.read(ROOT / f"packaging/linux/amigo-amm{suffix}.desktop", encoding="utf-8")
            entry = menu["Desktop Entry"]
            self.assertEqual(entry["MimeType"], "audio/x-amigo-musician-module;")
            self.assertEqual(entry["X-KDE-Priority"], "TopLevel")
            self.assertEqual(entry["Actions"], "".join(v[0] + ";" for v in verbs))
            for action, verb, app, _, _, name in verbs:
                section = menu["Desktop Action " + action]
                option = " --enqueue" if verb == "enqueue" else ""
                command = f"{app}{option} %F"
                if suffix:
                    command = f"flatpak run --command={app} --file-forwarding it.baram.suite.Amigo{option} @@ %F @@"
                self.assertEqual(section["Exec"], command)
                self.assertEqual(section["Name[ko]"], name)

    def test_flatpak_enqueue_is_secondary_to_normal_amm_handlers(self):
        menu = ConfigParser(interpolation=None)
        menu.read(ROOT / "packaging/linux/amigo-enqueue.desktop", encoding="utf-8")
        entry = menu["Desktop Entry"]
        self.assertTrue(entry.getboolean("NoDisplay"))
        self.assertEqual(entry["Exec"], "amigo-player --enqueue %F")
        self.assertEqual(entry["MimeType"], fa.SONG_MIME + ";")
        self.assertNotIn(fa.SONG_MIME, fa.mime_database())
        db = ET.fromstring(fa.mime_database(flatpak=True))
        items = {item.get("type"): item for item in db}
        self.assertFalse(items[fa.SONG_MIME].findall("{*}glob"))
        children = [name for name, item in items.items()
                    if any(p.get("type") == fa.SONG_MIME for p in item.findall("{*}sub-class-of"))]
        self.assertEqual(children, ["audio/x-amigo-musician-module"])
        for app in ("musician", "player"):
            self.assertIn(children[0], fa.mimes(app))
            self.assertNotIn(fa.SONG_MIME, fa.mimes(app))

    def test_android_view_filters_only_cover_the_right_app(self):
        root = ET.parse(ROOT / "android/AndroidManifest.xml")
        ns = "{http://schemas.android.com/apk/res/android}"
        for app in ("player", "instrument"):
            activity = next(a for a in root.iter("activity") if a.get(ns+"name") == "." + fa.NAMES[app] + "Activity")
            filters = [f for f in activity.findall("intent-filter")
                       if any(a.get(ns+"name") == "android.intent.action.VIEW" for a in f.findall("action"))]
            types = [{d.get(ns+"mimeType") for d in f.findall("data")} - {None} for f in filters]
            self.assertIn(set(fa.mimes(app)), types)
            if app == "instrument":
                binary = filters[types.index({"application/octet-stream"})]
                self.assertEqual({d.get(ns+"pathSuffix") for d in binary.findall("data")} - {None},
                                 {"." + form for ext in fa.extensions(app) for form in (ext, ext.upper())})
            for intent, group in zip(filters, types):
                if "*/*" in group:
                    self.assertEqual(app, "player")
                    self.assertTrue(any(d.get(ns+"pathSuffix") for d in intent.findall("data")))


if __name__ == "__main__":
    unittest.main()
