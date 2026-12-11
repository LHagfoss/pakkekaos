#!/usr/bin/env bash
# Usage: curl -fsSL https://pakkekaos.lhagfoss.com/install | bash
set -euo pipefail

main() {
    local repo=https://github.com/LHagfoss/pakkekaos
    local bin_dir=${PAKKEKAOS_BIN_DIR:-} platform asset
    tmp=$(mktemp -d)
    trap 'rm -rf -- "$tmp"' EXIT

    case "$(uname -s):$(uname -m)" in
        Darwin:*) platform=macos-universal ;;
        Linux:x86_64) platform=linux-x86_64 ;;
        *) echo "Sorry, Pakkekaos does not run on $(uname -sm) yet." >&2; exit 1 ;;
    esac
    asset=pakkekaos-$platform.tar.gz

    echo "Downloading Pakkekaos..."
    if [[ -n "${PAKKEKAOS_INSTALL_ARTIFACTS:-}" ]]; then
        cp -- "$PAKKEKAOS_INSTALL_ARTIFACTS/$asset" "$PAKKEKAOS_INSTALL_ARTIFACTS/SHA256SUMS" "$tmp/"
    else
        curl -fsSL "$repo/releases/latest/download/$asset" -o "$tmp/$asset"
        curl -fsSL "$repo/releases/latest/download/SHA256SUMS" -o "$tmp/SHA256SUMS"
    fi
    (
        cd "$tmp"
        awk -v a="$asset" '$2 == a { print; n++ } END { if (n != 1) exit 1 }' SHA256SUMS > checksum
        if command -v sha256sum >/dev/null; then
            sha256sum -c checksum >/dev/null
        else
            shasum -a 256 -c checksum >/dev/null
        fi
        tar -xzf "$asset" pakkekaos
        ./pakkekaos --version
    )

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

    echo
    echo "Installed! Start the game with:"
    echo
    case ":$PATH:" in
        *":$bin_dir:"*) echo "    pakkekaos" ;;
        *) echo "    $bin_dir/pakkekaos" ;;
    esac
    echo
}

# Run only once the whole script has been downloaded.
main "$@"
