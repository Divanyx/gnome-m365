#!/bin/sh
# Builds both apps and installs them for the current user. No root needed.
set -eu
cd "$(dirname "$0")"
command -v cargo >/dev/null 2>&1 || PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --locked
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"
for pair in gnoteams:Gnoteams gnoutlook:Gnoutlook; do
  b=${pair%%:*}; id=io.github.divanyx.${pair##*:}
  install -Dm755 "target/release/$b" "$bin/$b"
  install -Dm644 "data/$id.svg" "$data/icons/hicolor/scalable/apps/$id.svg"
  # The full path, so the launcher does not depend on the session's PATH.
  sed "s|^Exec=$b|Exec=$bin/$b|" "data/$id.desktop" > "target/$id.desktop"
  install -Dm644 "target/$id.desktop" "$data/applications/$id.desktop"
done
update-desktop-database "$data/applications" 2>/dev/null || true
gtk4-update-icon-cache -qtf "$data/icons/hicolor" 2>/dev/null || true
echo "Installed. Start Gnoteams and Gnoutlook from the app grid."
