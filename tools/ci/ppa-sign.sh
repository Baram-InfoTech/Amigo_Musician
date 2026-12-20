#!/usr/bin/env bash
# 승인이 끝난 일회용 러너에서만 사용한다. 배포 전에는 서명 도구의 모의 전송으로 검사한다.
set -euo pipefail
umask 077
mode=${1:?--simulate or --upload}
[[ $mode == --simulate || $mode == --upload ]]
[[ ${PPA_TARGET:?} =~ ^[a-z0-9][a-z0-9.+-]*/[a-z0-9][a-z0-9.+-]*$ ]]
[[ ${PPA_GPG_FINGERPRINT:?} =~ ^[0-9A-F]{40}$ ]]
[[ -n ${PPA_GPG_PASSPHRASE:?} && -n ${PPA_GPG_PRIVATE_KEY:?} ]]
if [[ $mode == --upload ]]; then
    [[ $GITHUB_REPOSITORY == Baram-InfoTech/Amigo_Musician && $GITHUB_REF == refs/heads/main ]]
fi
case ${PPA_SERIES:-both} in
    noble) changes=(*'~ubuntu24.04.1_source.changes') ;;
    resolute) changes=(*'~ubuntu26.04.1_source.changes') ;;
    both) changes=(*_source.changes); [[ ${#changes[@]} == 2 ]] ;;
    *) exit 2 ;;
esac
export GNUPGHOME
GNUPGHOME=$(mktemp -d "${RUNNER_TEMP:?}/ppa-key-XXXXXXXX")
trap 'gpgconf --kill gpg-agent || true; rm -rf -- "$GNUPGHOME"' EXIT
printf '%s' "$PPA_GPG_PASSPHRASE" > "$GNUPGHOME/pass"
printf '%s' "$PPA_GPG_PRIVATE_KEY" | base64 --decode | gpg --batch --import
unset PPA_GPG_PRIVATE_KEY PPA_GPG_PASSPHRASE
gpg --batch --list-secret-keys "$PPA_GPG_FINGERPRINT" >/dev/null
cat > "$GNUPGHOME/ppa-gpg" <<'SCRIPT'
#!/bin/sh
exec gpg --batch --no-tty --pinentry-mode loopback --passphrase-file "$GNUPGHOME/pass" "$@"
SCRIPT
chmod 700 "$GNUPGHOME/ppa-gpg"
export PATH="$GNUPGHOME:$PATH"
for file in "${changes[@]}"; do
    [[ -f "$file" ]]
    debsign --no-conf -pppa-gpg -k"$PPA_GPG_FINGERPRINT" "$file"
    for signed in "${file%_source.changes}.dsc" "${file%.changes}.buildinfo" "$file"; do
        gpg --batch --status-fd=1 --verify "$signed" |
            awk -v fp="$PPA_GPG_FINGERPRINT" '$2=="VALIDSIG" && ($3==fp || $NF==fp){ok=1} END{exit !ok}'
    done
    dput -s "ppa:$PPA_TARGET" "$file"
done
# 두 배포판의 서명이 모두 유효한 뒤에만 실제 전송한다.
if [[ "$mode" == --upload ]]; then
    for file in "${changes[@]}"; do
        dput "ppa:$PPA_TARGET" "$file"
    done
fi
