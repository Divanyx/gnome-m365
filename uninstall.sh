#!/bin/sh
# Removes the apps. --purge also removes the sign-in, cache and settings.
set -eu
data="${XDG_DATA_HOME:-$HOME/.local/share}"
for pair in gnoteams:Gnoteams gnoutlook:Gnoutlook; do
  b=${pair%%:*}; id=io.github.divanyx.${pair##*:}
  "$HOME/.local/bin/$b" --quit 2>/dev/null || true
  rm -f "$HOME/.local/bin/$b" "$data/applications/$id.desktop" \
    "$data/icons/hicolor/scalable/apps/$id.svg" "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.desktop"
  if [ "${1:-}" = --purge ]; then
    rm -rf "$data/$b" "${XDG_CACHE_HOME:-$HOME/.cache}/$b" "${XDG_CONFIG_HOME:-$HOME/.config}/$b"
  fi
done
update-desktop-database "$data/applications" 2>/dev/null || true
