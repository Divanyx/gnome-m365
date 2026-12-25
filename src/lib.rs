//! A native GNOME shell around Microsoft's Teams and Outlook web clients.
//!
//! One process per app, one WebKit view, no toolkit of its own: windows,
//! dialogs, notifications, downloads and links are the desktop's.

mod links;
mod memory;
mod settings;
mod shell;
mod theme;
mod tokens;

use adw::prelude::*;
use gtk::{gio, glib};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App {
    Teams,
    Outlook,
}

pub struct Profile {
    pub app: App,
    pub id: &'static str,
    pub bin: &'static str,
    pub name: &'static str,
    pub home: &'static str,
    /// Desktop id of the other app, for links that belong there.
    pub sibling: &'static str,
    /// What the app introduces itself as, where WebKitGTK's own name is refused.
    pub user_agent: Option<&'static str>,
    /// MiB; well above what the page needs right after loading.
    pub memory_limit: i32,
}

pub static TEAMS: Profile = Profile {
    app: App::Teams,
    id: "io.github.divanyx.Gnoteams",
    bin: "gnoteams",
    name: "Gnoteams",
    home: "https://teams.cloud.microsoft/",
    sibling: "io.github.divanyx.Gnoutlook",
    user_agent: None,
    memory_limit: 3072,
};

pub static OUTLOOK: Profile = Profile {
    app: App::Outlook,
    id: "io.github.divanyx.Gnoutlook",
    bin: "gnoutlook",
    name: "Gnoutlook",
    home: "https://outlook.office.com/mail/",
    sibling: "io.github.divanyx.Gnoteams",
    // Exchange answers WebKit on Linux with OwaBasicUnsupportedException, so
    // the server sees the same engine on macOS. page/outlook.js tells the page
    // the truth again, which keeps Ctrl shortcuts.
    user_agent: Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15"),
    memory_limit: 1536,
};

/// UI text: German on a German desktop, English everywhere else.
pub(crate) fn tr(en: &'static str, de: &'static str) -> &'static str {
    thread_local!(static DE: bool = glib::language_names().first().is_some_and(|l| l.starts_with("de")));
    if DE.with(|d| *d) { de } else { en }
}

pub fn run(p: &'static Profile) -> glib::ExitCode {
    // JavaScriptCore sizes its heap by the machine's memory. Told of 1 GiB, it
    // collects earlier: about 500 MiB less while Teams loads, at the same speed.
    if std::env::var_os("JSC_forceRAMSize").is_none() {
        // SAFETY: nothing else runs yet; this is the first thing main() does.
        unsafe { std::env::set_var("JSC_forceRAMSize", "1073741824") };
    }
    glib::set_prgname(Some(p.id));
    glib::set_application_name(p.name);
    let app = adw::Application::builder()
        .application_id(p.id)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.set_option_context_parameter_string(Some("[URL]"));
    for (name, short, text) in [
        ("hidden", 0u8, "Start in the background"),
        ("quit", b'q', "Quit the running instance"),
        ("status", 0, "Print the state of the running instance"),
    ] {
        app.add_main_option(name, short.into(), glib::OptionFlags::NONE, glib::OptionArg::None, text, None);
    }

    let shell = std::cell::OnceCell::<&'static shell::Shell>::new();
    app.connect_command_line(move |app, cmd| {
        let options = cmd.options_dict();
        let running = shell.get().is_some();
        if options.contains("quit") {
            if running {
                app.quit();
            }
            return 0.into();
        }
        if options.contains("status") && !running {
            cmd.print_literal("not running\n");
            return 1.into();
        }
        let shell = shell.get_or_init(|| shell::Shell::new(p, app));
        if options.contains("status") {
            cmd.print_literal(&shell.status());
            return 0.into();
        }
        let urls: Vec<String> = cmd.arguments().iter().skip(1).filter_map(|a| a.to_str().map(str::to_owned)).collect();
        shell.start(!running, options.contains("hidden"), &urls);
        0.into()
    });
    app.run()
}
