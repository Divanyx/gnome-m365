# Gnoteams & Gnoutlook

Microsoft Teams and Outlook as light GNOME apps: Rust, GTK 4, libadwaita and the
system's WebKitGTK 6.0. No Electron, no bundled browser. Not affiliated with Microsoft.

> **Early version.** Built and tested on CachyOS with GNOME 51. Calls, screen sharing and
> the look of the signed-in apps have not been verified yet. Reports are welcome.

Both show Microsoft's own web clients, so sign-in and features are Microsoft's.
Everything around them is native.

- Colors (light/dark, accent, `gtk.css`) and the UI font follow the desktop, live.
- Links open in the default browser. Teams links open in Gnoteams, Outlook links in Gnoutlook.
- Native notifications, downloads, and sign-in and pop-out windows.
- Closing the window keeps the app in the background; Ctrl+Q quits.
- A hidden page over the memory limit (3 GiB for Teams, 1.5 GiB for Outlook by default) is restarted, never
  during a call, a download or with unsent text.

## Install

Needs `gtk4 libadwaita webkitgtk-6.0 gst-plugins-good gst-plugins-bad` and a Rust toolchain.

    ./install.sh                # for the current user, no root
    ./uninstall.sh [--purge]    # --purge also removes sign-in, cache and settings

Default mail app: `xdg-mime default io.github.divanyx.Gnoutlook.desktop x-scheme-handler/mailto`

## Limits

- Memory is mostly Microsoft's page: measured right after signing in, about 2 GB for Teams and
  0.7 GB for Outlook. The native part is about 60 MB.
- WebKitGTK has no WebAuthn: passkeys and security keys do not work.
- WebRTC in WebKitGTK is young; whether calls work depends on the distribution's build.

## Development

`cargo test`. `M365_DEBUG=1` prints routing and enables the inspector, `M365_DRY_RUN=1`
opens nothing outside. Debug builds also take `M365_FIXTURE=page.html` (shown as if the
app's server sent it) and `M365_SNAPSHOT=out.png`. `gnoteams --status` prints the state.

`src/theme.rs` palette and style sheet, `src/tokens.rs` Fluent tokens, `src/links.rs`
link routing, `src/shell.rs` the app, `src/page/` the scripts in the page.
