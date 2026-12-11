#!/usr/bin/env bash
# Usage: curl -fsSL https://pakkekaos.lhagfoss.com/install | bash
# `pakkekaos --update` runs this too, with PAKKEKAOS_HAVE set to its version.
set -euo pipefail

R='' Y='' G='' W='' D='' N=''
if [[ -t 1 && -z "${NO_COLOR:-}" ]]; then
    R=$'\033[38;5;203m' Y=$'\033[38;5;221m' G=$'\033[38;5;78m' W=$'\033[1;97m' D=$'\033[2m' N=$'\033[0m'
fi
LOGO=(
    '█▀█ █▀█ █ █ █ █ █▀▀ █ █ █▀█ █▀█ █▀▀'
    '█▀▀ █▀█ █▀▄ █▀▄ █▀  █▀▄ █▀█ █ █ ▀▀█'
    '▀   ▀ ▀ ▀ ▀ ▀ ▀ ▀▀▀ ▀ ▀ ▀ ▀ ▀▀▀ ▀▀▀'
)
fancy=false tmp='' job='' shown=0 tick=0 snow1='' snow2=''

cleanup() {
    if [[ -n "$job" ]]; then kill "$job" 2>/dev/null || true; fi
    if $fancy; then printf '%s\033[?25h' "$N"; fi
    if [[ -n "$tmp" ]]; then rm -rf -- "$tmp"; fi
}

fail() {
    printf '\n%s\n' "$1" >&2
    exit 1
}

# One frame: snow, the logo and a bar at $1 percent.
draw() {
    local pct=$1 text=$2 i bar='' c
    if [[ $((tick % 3)) -eq 0 ]]; then
        snow2=$snow1 snow1=''
        for ((i = 0; i < 40; i++)); do
            case $((RANDOM % 22)) in
                0) snow1+='*' ;;
                1 | 2) snow1+='·' ;;
                *) snow1+=' ' ;;
            esac
        done
    fi
    for ((i = 0; i < 30; i++)); do
        if [[ $((i * 100)) -lt $((pct * 30)) ]]; then
            # Striped like a candy cane that turns.
            if [[ $(((i + tick / 2) % 4)) -lt 2 ]]; then c=$R; else c=$W; fi
            bar+="${c}█"
        else
            bar+="$N${D}─"
        fi
    done
    if [[ $tick -gt 0 ]]; then printf '\033[8A'; fi
    tick=$((tick + 1))
    printf '\r\033[K  %s\n\033[K  %s\n' "$D$snow1$N" "$D$snow2$N"
    for i in 0 1 2; do printf '\033[K    %s\n' "$R${LOGO[i]}$N"; done
    printf '\033[K\n\033[K  %s %s%3d%%%s\n\033[K  %s\n' "$bar$N" "$Y" "$pct" "$N" "$text"
}

# Moves the bar smoothly to $1 percent.
glide() {
    while $fancy && [[ $shown -lt $1 ]]; do
        shown=$((shown + 2 > $1 ? $1 : shown + 2))
        draw "$shown" "$2"
        sleep 0.03
    done
}

# Downloads $1 to $2, with the bar.
download() {
    if ! $fancy; then
        curl -fsSL "$1" -o "$2" || fail "Could not download Pakkekaos."
        return
    fi
    local total size pct
    total=$(curl -fsSLI "$1" | tr -d '\r' |
        awk 'tolower($1) == "content-length:" { n = $2 } END { print n + 0 }') || total=0
    : >"$2"
    curl -fsSL "$1" -o "$2" 2>"$tmp/error" &
    job=$!
    while kill -0 "$job" 2>/dev/null; do
        size=$(wc -c <"$2")
        pct=$((total > 0 ? size * 90 / total : 0))
        if [[ $shown -lt $pct ]]; then shown=$((shown + 4 > pct ? pct : shown + 4)); fi
        draw "$shown" "Downloading..."
        sleep 0.04
    done
    wait "$job" || fail "Could not download Pakkekaos. $(cat "$tmp/error")"
    job=''
    glide 90 "Downloading..."
}

# Checks and unpacks $1. Chained, since `set -e` is off in a condition.
unpack() {
    cd "$tmp" &&
        awk -v a="$1" '$2 == a { print; n++ } END { if (n != 1) exit 1 }' SHA256SUMS >checksum &&
        if command -v sha256sum >/dev/null; then
            sha256sum -c checksum >/dev/null 2>&1
        else
            shasum -a 256 -c checksum >/dev/null 2>&1
        fi &&
        tar -xzf "$1" pakkekaos
}

main() {
    local repo=https://github.com/LHagfoss/pakkekaos
    local bin_dir=${PAKKEKAOS_BIN_DIR:-} have=${PAKKEKAOS_HAVE:-}
    local platform asset tag version cols tick_mark="${G}✓${N}"
    trap cleanup EXIT
    trap 'exit 130' INT TERM
    tmp=$(mktemp -d)

    case "$(uname -s):$(uname -m)" in
        Darwin:*) platform=macos-universal ;;
        Linux:x86_64) platform=linux-x86_64 ;;
        Linux:aarch64 | Linux:arm64) platform=linux-aarch64 ;;
        MINGW*:* | MSYS*:* | CYGWIN*:*)
            fail "On Windows, paste this in PowerShell instead:
    irm https://pakkekaos.lhagfoss.com/install.ps1 | iex"
            ;;
        *) fail "Sorry, Pakkekaos does not run on $(uname -sm) yet." ;;
    esac
    asset=pakkekaos-$platform.tar.gz

    cols=$({ stty size </dev/tty; } 2>/dev/null | awk '{ print $2 }') || cols=0
    if [[ -t 1 && "${TERM:-dumb}" != dumb && ${cols:-0} -ge 46 ]]; then
        fancy=true
        printf '\033[?25l\n'
        draw 0 "Looking for the newest version..."
    else
        echo "Downloading Pakkekaos..."
    fi

    if [[ -n "${PAKKEKAOS_INSTALL_ARTIFACTS:-}" ]]; then
        cp -- "$PAKKEKAOS_INSTALL_ARTIFACTS/$asset" "$PAKKEKAOS_INSTALL_ARTIFACTS/SHA256SUMS" "$tmp/"
        glide 90 "Copying..."
    else
        # The newest release is wherever this page sends us.
        tag=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$repo/releases/latest") ||
            fail "Could not reach GitHub. Check your internet connection."
        tag=${tag##*/}
        if [[ "$tag" == "v$have" ]]; then
            glide 100 "Looking for the newest version..."
            if $fancy; then printf '\033[1A\033[K'; fi
            echo "  $tick_mark You already have the newest version, $have."
            return
        fi
        curl -fsSL "$repo/releases/download/$tag/SHA256SUMS" -o "$tmp/SHA256SUMS" ||
            fail "Could not download Pakkekaos."
        download "$repo/releases/download/$tag/$asset" "$tmp/$asset"
    fi

    (unpack "$asset") || fail "The download is damaged. Try again."
    version=$("$tmp/pakkekaos" --version) || fail "Pakkekaos does not run on this computer."
    version=${version#* }

    if [[ -z "$bin_dir" ]]; then
        if [[ -d /usr/local/bin && -w /usr/local/bin ]]; then
            bin_dir=/usr/local/bin
        else
            bin_dir=$HOME/.local/bin
        fi
    fi
    mkdir -p -- "$bin_dir"
    # Rename into place so reinstalling over a running game is safe.
    install -m 755 "$tmp/pakkekaos" "$bin_dir/.pakkekaos.new"
    mv -f -- "$bin_dir/.pakkekaos.new" "$bin_dir/pakkekaos"
    glide 100 "Unwrapping..."

    if $fancy; then printf '\033[1A\033[K'; fi
    if [[ -n "$have" ]]; then
        echo "  $tick_mark Updated ${have} → ${W}${version}${N}"
        return
    fi
    echo "  $tick_mark Installed $W$version$N"
    echo
    echo "  Start the game with:"
    echo
    case ":$PATH:" in
        *":$bin_dir:"*) echo "      ${Y}pakkekaos$N" ;;
        *) echo "      $Y$bin_dir/pakkekaos$N" ;;
    esac
    echo
}

# Run only once the whole script has been downloaded.
main "$@"
