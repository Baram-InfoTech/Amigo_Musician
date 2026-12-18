# Sourced by the desktop package builders. Keep local builds out of release uploads.
case "${AMIGO_ACE_LEGO:-0}:${AMIGO_ACE_FLASH:-0}" in
    0:0) desktop_feature= ;;
    1:0) desktop_feature=ace-lego ;;
    0:1|1:1) desktop_feature=ace-flash ;;
    *) echo "Invalid desktop feature selection" >&2; exit 2 ;;
esac
amigo_features=(--no-default-features)
dist="${AMIGO_DIST_DIR:-$PWD/dist}"
if [[ -n $desktop_feature ]]; then
    if [[ ${AMIGO_FLATPAK_PROFILE:-} == store ]]; then
        echo "Store packages require the standard build" >&2
        exit 2
    fi
    amigo_features+=(--features "$desktop_feature")
    dist="$PWD/build/local-packages/$desktop_feature"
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
