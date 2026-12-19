#!/usr/bin/env bash
# 관리자가 신뢰하는 로컬 터미널에서 한 번만 실행한다. 키를 디스크에 복제하거나 출력하지 않는다.
set +x
set -euo pipefail
repo=Baram-InfoTech/Amigo_Musician
environment=release-signing
store=${1:?사용법: bash tools/ci/register-signing.sh <정식 Android PKCS12 파일>}
[[ -t 0 && -r "$store" ]] || { echo '로컬 터미널과 읽을 수 있는 키 파일이 필요합니다.' >&2; exit 1; }
[[ $(gh api user --jq .login) == Baram-InfoTech ]]
[[ $(gh repo view --json nameWithOwner --jq .nameWithOwner) == "$repo" ]]
api="repos/$repo/environments/$environment"
rules=$(gh api "$api" --jq '.can_admins_bypass == false and .deployment_branch_policy.custom_branch_policies and
  ([.protection_rules[] | select(.type=="required_reviewers") | .reviewers[].reviewer.login] == ["Baram-InfoTech"])')
branches=$(gh api "$api/deployment-branch-policies" --jq '.total_count==1 and .branch_policies[0].type=="branch" and .branch_policies[0].name=="main"')
[[ $rules == true && $branches == true ]] || { echo '승인 환경의 보호 규칙을 확인하세요.' >&2; exit 1; }

read -r fingerprint certificate < <(PYTHONPATH=tools python3 -c \
    'from release_sign import GPG_FINGERPRINT, ANDROID_CERT; print(GPG_FINGERPRINT, ANDROID_CERT)')
printf '%s\n' "$repo → $environment" "GPG $fingerprint" "Android SHA-256 $certificate"
read -rp '이 환경에 Android 키, GPG 비밀키 및 두 암호를 등록하거나 덮어씁니다. 계속하려면 YES 입력: ' confirm
[[ $confirm == YES ]] || exit 1

# 모든 입력은 전송 전에 검사한다. 암호가 명령행 인자로 남지 않게 한다.
read -rsp 'Android 키 저장소 암호: ' android_pass
echo
[[ -n $android_pass ]]
actual=$(KEY_PASS="$android_pass" keytool -exportcert -keystore "$store" -storetype PKCS12 \
    -storepass:env KEY_PASS -alias amigo | sha256sum | cut -d ' ' -f1)
[[ $actual == "$certificate" ]] || { echo '기존 Android 인증서가 아닙니다.' >&2; exit 1; }
read -rsp 'GPG 서명키 암호: ' gpg_pass
echo
[[ -n $gpg_pass ]]
armored=$(printf '%s\n' "$gpg_pass" | gpg --batch --pinentry-mode loopback --passphrase-fd 0 \
    --armor --export-secret-keys "$fingerprint!")
[[ -n $armored ]]
encoded=$(base64 -w0 "$store")
for value in "$armored" "$encoded"; do
    (( ${#value} < 49152 )) || { echo 'GitHub Secret 크기 제한 초과' >&2; exit 1; }
done
unset value
register() {
    printf '%s' "$2" | gh secret set "$1" --env "$environment" --repo "$repo"
}
register ANDROID_KEYSTORE_BASE64 "$encoded"
register ANDROID_STORE_PASSWORD "$android_pass"
register GPG_PRIVATE_KEY "$armored"
register GPG_PASSPHRASE "$gpg_pass"
unset encoded armored android_pass gpg_pass
gh secret list --env "$environment" --repo "$repo"
