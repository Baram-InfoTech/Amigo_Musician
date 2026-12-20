"""서명·모의 전송을 마친 PPA 소스를 배포판별로 한 번씩 전송한다."""
import os
import subprocess
import sys
import time

RETRY_DELAYS = (30, 90)
FTP_ERROR = "550 Requested action not taken: internal server error"


def first_file_failed(changes, log):
    # dput은 .changes를 마지막에 보낸다. 첫 파일 거부가 명확할 때만 다시 보낸다.
    dsc = changes.removesuffix("_source.changes") + ".dsc"
    transfers = [line.strip() for line in log.splitlines() if line.lstrip().startswith("Uploading ")]
    files = [line for line in transfers if not line.startswith("Uploading to ")]
    return files == [f"Uploading {dsc}: {FTP_ERROR}"] and "Successfully uploaded" not in log


def upload(target, changes):
    for file in changes:
        for attempt in range(len(RETRY_DELAYS) + 1):
            result = subprocess.run(
                ["dput", target, file], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                text=True, errors="replace", env={**os.environ, "LC_ALL": "C.UTF-8"},
            )
            print(result.stdout, end="", flush=True)
            if result.returncode == 0:
                break
            if attempt == len(RETRY_DELAYS) or not first_file_failed(file, result.stdout):
                print(f"::error::{file} 전송 실패. Launchpad 접수 내역을 확인한 뒤 "
                      "미접수 배포판만 series로 선택하세요.", flush=True)
                return result.returncode
            delay = RETRY_DELAYS[attempt]
            print(f"::warning::{file} 첫 파일 FTP 550 오류. {delay}초 뒤 재시도합니다.", flush=True)
            time.sleep(delay)
    return 0


if __name__ == "__main__":
    sys.exit(upload(sys.argv[1], sys.argv[2:]))
