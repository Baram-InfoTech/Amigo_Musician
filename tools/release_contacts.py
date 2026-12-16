"""Read the release contact without storing it in tracked package templates."""
import argparse
from base64 import b64encode
import json
import os
import re
from pathlib import Path
from xml.sax.saxutils import escape

CATALOG = Path(__file__).resolve().parents[1] / "android/assets/about/catalog.json"


def address(variable):
    value = os.environ.get(variable, "")
    if value and not re.fullmatch(r"[A-Za-z0-9_+.%'-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+", value):
        raise ValueError(f"Invalid email address in {variable}")
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("deb-maintainer")
    for command in ("android-catalog", "appstream", "privacy"):
        commands.add_parser(command).add_argument("output", type=Path)
    args = parser.parse_args()
    # 공개 메타데이터에는 등록 계정 주소를 넣지 않는다.
    support = address("AMIGO_SUPPORT_EMAIL")
    if args.command == "appstream":
        if support:
            xml = args.output.read_text(encoding="utf-8")
            args.output.write_text(xml.replace("</component>", f"  <update_contact>{escape(support)}</update_contact>\n</component>"), encoding="utf-8")
        return
    if args.command == "privacy":
        page = (CATALOG.parents[3] / "docs/guide/privacy.html").read_text(encoding="utf-8")
        contact = b64encode(support.encode("ascii")).decode()
        args.output.write_text(page.replace('data-contact=""', f'data-contact="{contact}"'), encoding="utf-8")
    elif args.command == "deb-maintainer":
        if not support:
            parser.error("Set AMIGO_SUPPORT_EMAIL for the required Debian Maintainer field")
        print(support)
    else:
        catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
        if support:
            catalog["developer"]["contact_email"] = support
        args.output.write_text(json.dumps(catalog, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
