#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Play 번들은 테스트 키로 서명하지 않는다. 서명·업로드는 분리된 단계다.
format=${1:-apk}
link_flags=()
case "$format" in
    apk|apk-unsigned) ;;
    aab)
        [[ -r "${BUNDLETOOL_JAR:-}" ]] || { echo "Set BUNDLETOOL_JAR to bundletool-all.jar" >&2; exit 1; }
        link_flags+=(--proto-format)
        ;;
    *) echo "Usage: $0 [apk|apk-unsigned|aab]" >&2; exit 2 ;;
esac
version=$(python3 tools/release_version.py sync)
python3 tools/file_associations.py --check
root="$PWD"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
bt="$sdk/build-tools/${AMIGO_BUILD_TOOLS:-36.0.0}"
platform="$sdk/platforms/android-36/android.jar"
for tool in aapt aapt2 d8 zipalign apksigner; do
    [[ -x "$bt/$tool" ]] || { echo "Android Build Tools not found: $bt/$tool" >&2; exit 1; }
done
[[ -r "$platform" ]] || { echo "Install SDK Platform android-36" >&2; exit 1; }

dist="${AMIGO_DIST_DIR:-$root/dist}"
mkdir -p build "$dist" android/build
# Keep the versioned output and the historical build/ alias consistent on concurrent builds.
exec 9>android/build/package.lock
flock 9
work=$(mktemp -d "$root/android/build/pkg-XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/classes" "$work/dex" "$work/shared-assets"
bash tools/build-android-player.sh "$work/native"
cp -R "$work/native/licenses" "$work/shared-assets/licenses"
cp packaging/linux/amigo-{instrument,player}.svg "$work/shared-assets/"
cp -R assets/fonts "$work/shared-assets/fonts"
# Package the four playable banks and their notice alongside the shared WebView assets.
for asset in android/assets/*; do
    case "$asset" in
        android/assets/sounds|android/assets/vendor) continue ;;
    esac
    cp -R "$asset" "$work/shared-assets/"
done
# 검토한 JS와 고지만 동봉한다. 사용하지 않는 소스맵이나 디코더는 복사하지 않는다.
mkdir "$work/shared-assets/vendor"
cp android/assets/vendor/{zip-core-2.25.1.min.js,fzstd-0.1.1.js,zip-LICENSE.txt,fzstd-LICENSE.txt} "$work/shared-assets/vendor/"
python3 tools/release_contacts.py privacy "$work/shared-assets/about/privacy.html"
python3 tools/release_contacts.py android-catalog "$work/shared-assets/about/catalog.json"
mkdir "$work/shared-assets/sounds"
cp android/assets/sounds/{keys,strings,wind,drums}.ami android/assets/sounds/FluidR3-LICENSE.txt "$work/shared-assets/sounds/"

"$bt/aapt2" compile --dir android/res -o "$work/resources.zip"
"$bt/aapt2" link "${link_flags[@]}" -I "$platform" --manifest android/AndroidManifest.xml --java "$work/res-src" \
    --min-sdk-version 26 --target-sdk-version 36 -A "$work/shared-assets" \
    -o "$work/base.apk" "$work/resources.zip"
javac --release 11 -Xlint:deprecation -cp "$platform" -d "$work/classes" "$work/res-src/amigo/instrument/R.java" android/src/amigo/instrument/*.java
jar cf "$work/classes.jar" -C "$work/classes" .
"$bt/d8" --min-api 26 --lib "$platform" --output "$work/dex" "$work/classes.jar"
if [[ "$format" == aab ]]; then
    # aapt2의 protobuf 리소스와 ABI별 라이브러리를 base 모듈 구조로 조립한다.
    module="$work/module"
    mkdir -p "$module/manifest" "$module/dex"
    unzip -q "$work/base.apk" -d "$module"
    mv "$module/AndroidManifest.xml" "$module/manifest/"
    cp "$work/dex/classes.dex" "$module/dex/"
    cp -R "$work/native/lib" "$module/"
    (cd "$module" && zip -q -r ../module.zip .)
    bundle="$work/amigo-suite-${version}-unsigned.aab"
    java -jar "$BUNDLETOOL_JAR" build-bundle --modules="$work/module.zip" --output="$bundle"
    java -jar "$BUNDLETOOL_JAR" validate --bundle="$bundle"
    python3 tools/release_version.py check --expect "$version" > /dev/null
    install -m644 "$bundle" "$dist/"
    echo "$dist/${bundle##*/}"
    exit 0
fi
zip -qj "$work/base.apk" "$work/dex/classes.dex"
(cd "$work/native" && zip -q -0 -r "$work/base.apk" lib -i '*.so')
"$bt/zipalign" -P 16 -f 4 "$work/base.apk" "$work/aligned.apk"

# 검수용 빌드는 키를 읽거나 로컬 키를 만들기 전에 종료한다.
if [[ "$format" == apk-unsigned ]]; then
    "$bt/zipalign" -P 16 -c 4 "$work/aligned.apk"
    badging=$("$bt/aapt" dump badging "$work/aligned.apk")
    [[ "$badging" == *"versionName='$version'"* ]] || exit 1
    install -m 644 "$work/aligned.apk" "$dist/amigo-suite-$version-unsigned.apk"
    echo "$dist/amigo-suite-$version-unsigned.apk"
    exit 0
fi

if [[ -n "${AMIGO_KEYSTORE:-}" ]]; then
    store="$AMIGO_KEYSTORE"
    alias="${AMIGO_KEY_ALIAS:?Set AMIGO_KEY_ALIAS to select the signing key}"
    : "${AMIGO_STORE_PASS:?Set AMIGO_STORE_PASS}"
    export AMIGO_KEY_PASS="${AMIGO_KEY_PASS:-$AMIGO_STORE_PASS}"
    flavor=release
else
    store="$root/android/signing/prototype.jks"
    alias=prototype
    export AMIGO_STORE_PASS=android AMIGO_KEY_PASS=android
    flavor=local
    if [[ ! -f "$store" ]]; then
        mkdir -p -m 700 "$(dirname "$store")"
        if [[ -f android/build/debug.jks ]]; then
            install -m 600 android/build/debug.jks "$store"
        else
            keytool -genkeypair -keystore "$work/new.jks" -storepass:env AMIGO_STORE_PASS \
                -keypass:env AMIGO_KEY_PASS -alias "$alias" -keyalg RSA -keysize 3072 \
                -validity 3650 -dname "CN=Amigo local prototype"
            install -m 600 "$work/new.jks" "$store"
        fi
    fi
fi

"$bt/apksigner" sign --ks "$store" --ks-key-alias "$alias" --ks-pass env:AMIGO_STORE_PASS \
    --key-pass env:AMIGO_KEY_PASS --v4-signing-enabled true --out "$work/signed.apk" "$work/aligned.apk"
"$bt/zipalign" -P 16 -c 4 "$work/signed.apk"
"$bt/apksigner" verify --verbose "$work/signed.apk"
badging=$("$bt/aapt" dump badging "$work/signed.apk")
apk_version=$(sed -n "s/^package: .*versionName='\([^']*\)'.*/\1/p" <<< "$badging")
[[ "$apk_version" == "$version" ]] || { echo "APK version $apk_version differs from release $version" >&2; exit 1; }
filename="amigo-suite-${version}-${flavor}.apk"
cp "$work/signed.apk" "$work/alias.apk"
python3 tools/release_version.py check --expect "$version" > /dev/null
mv -f -- "$work/alias.apk" build/amigo-instrument.apk
mv -f -- "$work/signed.apk.idsig" build/amigo-instrument.apk.idsig
mv -f -- "$work/signed.apk" "$dist/$filename"
echo "$dist/$filename"
