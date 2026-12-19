# 정식 데스크톱에는 두 연동을 함께 넣고 모델과 런타임은 설치 후에만 받는다.
case "${AMIGO_ACE_LEGO:-0}:${AMIGO_ACE_FLASH:-1}" in
    0:0) desktop_feature= ;;
    1:0) desktop_feature=ace-lego ;;
    0:1|1:1) desktop_feature=ace-flash ;;
    *) echo "Invalid desktop feature selection" >&2; exit 2 ;;
esac
amigo_features=(--no-default-features)
dist="${AMIGO_DIST_DIR:-$PWD/dist}"
if [[ -n $desktop_feature ]]; then
    amigo_features+=(--features "$desktop_feature")
fi
if [[ $desktop_feature != ace-flash ]]; then
    if [[ ${AMIGO_FLATPAK_PROFILE:-} == store ]]; then
        echo "Store packages require the standard build" >&2
        exit 2
    fi
    dist="$PWD/build/local-packages/${desktop_feature:-minimal}"
fi

# Also check a reused Steam depot and the actual stripped executables.
check_musician_build() {
    local binary=$1 actual=
    if LC_ALL=C grep -aFq AMIGO_LEGO_HOME "$binary"; then
        actual=ace-lego
    elif [[ $? != 1 ]]; then
        return 1
    fi
    if LC_ALL=C grep -aFq ACEMUSIC_HOST "$binary"; then
        [[ $actual == ace-lego ]] || return 1
        actual=ace-flash
    elif [[ $? != 1 ]]; then
        return 1
    fi
    if [[ $actual != "$desktop_feature" ]]; then
        echo "Unexpected integration in $binary" >&2
        return 1
    fi
}
