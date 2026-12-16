"""Add native Windows Installer dialogs after wixl has built the cabinet."""
import subprocess
import sys
import tempfile
from pathlib import Path

# IDT schemas use the native Windows Installer column types and composite keys.
SCHEMAS = {
    "Dialog": ("Dialog HCentering VCentering Width Height Attributes Title Control_First Control_Default Control_Cancel",
               "s72 i2 i2 i2 i2 I4 L128 s50 S50 S50", "Dialog"),
    "Control": ("Dialog_ Control Type X Y Width Height Attributes Property Text Control_Next Help",
                "s72 s50 s20 i2 i2 i2 i2 I4 S50 L0 S50 L50", "Dialog_ Control"),
    "ControlEvent": ("Dialog_ Control_ Event Argument Condition Ordering",
                     "s72 s50 s50 L255 S255 I2", "Dialog_ Control_ Event Argument Condition"),
    "ControlCondition": ("Dialog_ Control_ Action Condition", "s72 s50 s50 S255", "Dialog_ Control_ Action Condition"),
    "EventMapping": ("Dialog_ Control_ Event Attribute", "s72 s50 s50 s50", "Dialog_ Control_ Event"),
    "ActionText": ("Action Description Template", "s72 L255 L255", "Action"),
    "TextStyle": ("TextStyle FaceName Size Color StyleBits", "s72 s32 i2 I4 I2", "TextStyle"),
}


def add_ui(msi):
    rows = {name: [] for name in SCHEMAS}
    progress, finish = "AmigoProgress", "AmigoFinish"
    rows["Dialog"] = [
        (progress, 50, 50, 360, 115, 1, "[ProductName]", "Cancel", "", "Cancel"),
        (finish, 50, 50, 360, 200, 3, "[ProductName]", "OK", "OK", "OK"),
    ]
    rows["TextStyle"] = [("AmigoHeading", "Segoe UI", 12, "", 1)]

    def control(dialog, name, kind, x, y, w, h, text="", attributes=3, next_control=""):
        rows["Control"].append((dialog, name, kind, x, y, w, h, attributes, "", text, next_control, ""))

    def translated(dialog, name, y, height, english, korean):
        for suffix, value, condition in (("En", english, "UserLanguageID <> 1042"),
                                         ("Ko", korean, "UserLanguageID = 1042")):
            key = name + suffix
            control(dialog, key, "Text", 16, y, 328, height, value, 2)
            rows["ControlCondition"].append((dialog, key, "Show", condition))

    translated(progress, "Heading", 12, 22, "{&AmigoHeading}Installing Amigo Suite",
               "{&AmigoHeading}아미고 시리즈 설치 중")
    control(progress, "CurrentFile", "Text", 16, 42, 328, 14)
    control(progress, "Bar", "ProgressBar", 16, 61, 328, 11)
    control(progress, "Cancel", "PushButton", 284, 85, 60, 18, "Cancel / 취소", next_control="Cancel")
    rows["ControlEvent"].append((progress, "Cancel", "EndDialog", "Exit", "1", 1))
    rows["EventMapping"] = [(progress, "Bar", "SetProgress", "Progress"),
                            (progress, "CurrentFile", "ActionData", "Text"),
                            (progress, "CurrentFile", "ActionText", "Text")]
    rows["ActionText"] = [
        ("InstallFiles", "Amigo Suite", "[1]"),
        ("CreateShortcuts", "Amigo Suite", "[1]"),
    ]
    translated(finish, "Heading", 12, 23, "{&AmigoHeading}Installed apps", "{&AmigoHeading}설치된 앱")
    translated(finish, "Musician", 44, 24, "Amigo Musician - Create sample instruments and record and edit music.",
               "아미고 뮤지션 - 샘플 악기를 만들고 연주를 녹음하고 편집합니다.")
    translated(finish, "Instrument", 74, 24, "Amigo Instrument - Play touch instruments and control Musician.",
               "아미고 인스트루먼트 - 터치 악기를 연주하고 뮤지션에 입력을 보냅니다.")
    translated(finish, "Player", 104, 24, "Amigo Player - Play AMM songs, MIDI files and tracker modules.",
               "아미고 플레이어 - AMM 곡과 MIDI 파일, 트래커 모듈을 재생합니다.")
    translated(finish, "Mcp", 134, 24, "Musician MCP server and AI skill - See docs/ai-integration.md for setup.",
               "뮤지션 MCP 서버와 AI 스킬 - 연결 방법은 docs/ai-integration.md를 확인하세요.")
    control(finish, "OK", "PushButton", 284, 170, 60, 18, "OK / 확인", next_control="OK")
    rows["ControlEvent"].append((finish, "OK", "EndDialog", "Return", "1", 1))

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        cmd = ["msibuild", str(msi)]
        page = folder / "_ForceCodepage.idt"
        page.write_bytes(b"\r\n\r\n949\t_ForceCodepage\r\n")
        subprocess.run([*cmd, "-i", str(page)], check=True)
        for table, (columns, types, keys) in SCHEMAS.items():
            data = [columns.split(), types.split(), [table, *keys.split()], *rows[table]]
            path = folder / (table + ".idt")
            path.write_bytes("".join("\t".join(map(str, row)) + "\r\n" for row in data).encode())
            cmd.extend(["-i", str(path)])
        for dialog, sequence in ((progress, 1290), (finish, -1)):
            condition = 'UILevel = 5 AND NOT (REMOVE ~= "ALL")'
            cmd.extend(["-q", "INSERT INTO `InstallUISequence` (`Action`,`Condition`,`Sequence`) "
                        f"VALUES ('{dialog}','{condition}',{sequence})"])
        subprocess.run(cmd, check=True)


if __name__ == "__main__":
    add_ui(Path(sys.argv[1]))
