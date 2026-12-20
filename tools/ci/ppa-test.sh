#!/usr/bin/env bash
# 이미지 생성 뒤 네트워크를 끄고, .dsc와 그 구성 파일만으로 다시 빌드한다.
set -euo pipefail
source_dir=${1:?source directory}
ubuntu=${2:?Ubuntu version}
case "$ubuntu" in 24.04|26.04) ;; *) exit 2 ;; esac
test "$(. /etc/os-release; echo "$VERSION_ID")" = "$ubuntu"
work=$(mktemp -d "${TMPDIR:?}/amigo-ppa-XXXXXXXX")
cd "$work"
export HOME="$work"
dpkg-source -x "$source_dir"/*"~ubuntu$ubuntu.1.dsc" source
cd source
test "$(dpkg-parsechangelog -S Distribution)" = "$(. /etc/os-release; echo "$VERSION_CODENAME")"
dpkg-buildpackage -B -us -uc -j"${JOBS:-3}"
cd ..
deb=(amigo-suite_*_amd64.deb)
dpkg-deb -f "${deb[0]}" Package Version Architecture Depends
test "$(dpkg-deb -f "${deb[0]}" Version)" = "$(dpkg-parsechangelog -l source/debian/changelog -S Version)"
dpkg-deb -x "${deb[0]}" installed
for app in musician player instrument mcp; do
    test -x "installed/usr/bin/amigo-$app"
    if ldd "installed/usr/bin/amigo-$app" | grep 'not found'; then exit 1; fi
done
desktop-file-validate installed/usr/share/applications/*.desktop
installed/usr/bin/amigo-mcp --version
test -f installed/usr/share/mime/packages/amigo-musician.xml
test -f installed/usr/share/amigo-suite/skills/amigo-musician/SKILL.md
echo "Ubuntu $ubuntu offline rebuild OK"
