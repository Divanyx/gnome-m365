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
}

pub static TEAMS: Profile = Profile {
    app: App::Teams,
    id: "io.github.divanyx.Gnoteams",
    bin: "gnoteams",
    name: "Gnoteams",
    home: "https://teams.microsoft.com/v2/",
    sibling: "io.github.divanyx.Gnoutlook",
};

pub static OUTLOOK: Profile = Profile {
    app: App::Outlook,
    id: "io.github.divanyx.Gnoutlook",
    bin: "gnoutlook",
    name: "Gnoutlook",
    home: "https://outlook.office.com/mail/",
    sibling: "io.github.divanyx.Gnoteams",
};

/// UI text: German on a German desktop, English everywhere else.
pub(crate) fn tr(en: &'static str, de: &'static str) -> &'static str {
    thread_local!(static DE: bool = glib::language_names().first().is_some_and(|l| l.starts_with("de")));
    if DE.with(|d| *d) { de } else { en }
}

pub fn run(p: &'static Profile) -> glib::ExitCode {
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
