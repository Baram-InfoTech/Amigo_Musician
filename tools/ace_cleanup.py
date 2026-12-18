"""Remove only the Flash library entries passed by the live generation task."""
import http.client
import json
import re
import sys


def remove(song_id):
    if not re.fullmatch(r"[0-9a-f]{32}", song_id):
        raise ValueError("잘못된 Flash 생성 ID")
    conn = http.client.HTTPConnection("127.0.0.1", 23765, timeout=5)
    try:
        body = json.dumps({"action": "delete_song", "id": song_id})
        conn.request("POST", "/api/library", body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        if response.status != 200:
            raise ValueError(f"Flash HTTP {response.status}")
        result = json.loads(response.read(4 << 20))
        if not isinstance(result.get("playlists"), list):
            raise ValueError("Flash 라이브러리 응답 확인 필요")
    finally:
        conn.close()


if __name__ == "__main__":
    failed = []
    for item in sys.argv[1:]:
        try:
            remove(item)
        except (OSError, ValueError, http.client.HTTPException) as error:
            failed.append(f"{item} · {error}")
    if failed:
        sys.exit("\n".join(failed))
