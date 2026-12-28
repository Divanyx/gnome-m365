use crate::links::{self, Kind};
use crate::settings::Settings;
use crate::theme::{self, Probe, Style};
use crate::{App, Profile, memory, tr};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use webkit::prelude::*;
use webkit::{LoadEvent, NavigationType, PolicyDecisionType, WebProcessTerminationReason, WebView};

const MINUTE: Duration = Duration::from_secs(60);

/// The whole app. There is exactly one, and it lives as long as the process,
/// so it is leaked and callbacks simply hold `&'static Shell`.
pub struct Shell {
    p: &'static Profile,
    app: adw::Application,
    settings: Settings,
    session: webkit::NetworkSession,
    context: webkit::WebContext,
    content: webkit::UserContentManager,
    window: adw::ApplicationWindow,
    bars: adw::ToolbarView,
    title: adw::WindowTitle,
    stack: gtk::Stack,
    error: adw::StatusPage,
    toasts: adw::ToastOverlay,
    progress: gtk::ProgressBar,
    view: WebView,
    probe: Probe,
    style: RefCell<Style>,
    popups: RefCell<Vec<(glib::WeakRef<WebView>, webkit::UserContentManager)>>,
    notes: RefCell<HashMap<String, webkit::Notification>>,
    unread: Cell<u32>,
    downloads: Cell<u32>,
    ready: Cell<bool>,
    failed: Cell<bool>,
    hidden_since: Cell<Option<Instant>>,
    last_recycle: Cell<Option<Instant>>,
    crashes: RefCell<Vec<Instant>>,
    inhibit: Cell<u32>,
    hold: OnceCell<gio::ApplicationHoldGuard>,
}

fn debug(what: &str, detail: &str) {
    thread_local!(static ON: bool = std::env::var_os("M365_DEBUG").is_some());
    if ON.with(|v| *v) {
        eprintln!("[{what}] {}", detail.chars().take(900).collect::<String>());
    }
}

/// A Rust string as a JavaScript literal.
fn js(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() || matches!(c, '<' | '\u{2028}' | '\u{2029}') => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn run_js(view: &WebView, code: &str) {
    view.evaluate_javascript(code, None, None, gio::Cancellable::NONE, |_| {});
}

/// Browser-grade settings, minus what a single app page never needs.
fn web_settings(p: &Profile) -> webkit::Settings {
    let settings = webkit::Settings::builder()
        .enable_webrtc(true)
        .enable_media_stream(true)
        .media_playback_requires_user_gesture(false)
        .javascript_can_access_clipboard(true)
        .javascript_can_open_windows_automatically(true)
        .hardware_acceleration_policy(webkit::HardwareAccelerationPolicy::Always)
        .enable_smooth_scrolling(true)
        .enable_page_cache(false)
        .enable_developer_extras(std::env::var_os("M365_DEBUG").is_some())
        .enable_write_console_messages_to_stdout(std::env::var_os("M365_DEBUG").is_some())
        .build();
    if let Some(agent) = std::env::var("M365_USER_AGENT").ok().as_deref().or(p.user_agent) {
        settings.set_user_agent(Some(agent));
    }
    settings
}

impl Shell {
    pub fn new(p: &'static Profile, app: &adw::Application) -> &'static Shell {
        let settings = Settings::load(p);
        let limit = settings.int("memory-limit", p.memory_limit);

        // WebKit sheds caches and collects garbage at these marks by itself.
        // It never kills: a page over the limit may be in a call.
        let mut pressure = webkit::MemoryPressureSettings::new();
        pressure.set_memory_limit(limit.max(256) as u32);
        pressure.set_strict_threshold(0.8);
        pressure.set_conservative_threshold(0.5);
        pressure.set_kill_threshold(0.0);
        pressure.set_poll_interval(30.0);

        let data = glib::user_data_dir().join(p.bin);
        let cache = glib::user_cache_dir().join(p.bin);
        let _ = std::fs::create_dir_all(&data);
        let session = webkit::NetworkSession::new(data.to_str(), cache.to_str());
        // Sign-in runs through frames of other Microsoft hosts.
        session.set_itp_enabled(false);
        if let Some(c) = session.cookie_manager() {
            c.set_accept_policy(webkit::CookieAcceptPolicy::Always);
            c.set_persistent_storage(&data.join("cookies.sqlite").to_string_lossy(), webkit::CookiePersistentStorage::Sqlite);
        }

        let context = webkit::WebContext::builder().memory_pressure_settings(&pressure).build();
        context.set_cache_model(webkit::CacheModel::DocumentBrowser);
        context.set_spell_checking_enabled(true);
        let langs: Vec<String> = glib::language_names().iter().filter(|l| l.len() == 5).map(|l| l.to_string()).collect();
        let mut langs: Vec<&str> = langs.iter().map(String::as_str).collect();
        if !langs.contains(&"en_US") {
            langs.push("en_US");
        }
        context.set_spell_checking_languages(&langs);

        let content = webkit::UserContentManager::new();
        let view = WebView::builder()
            .web_context(&context)
            .network_session(&session)
            .user_content_manager(&content)
            .settings(&web_settings(p))
            .vexpand(true)
            .build();

        let title = adw::WindowTitle::new(p.name, "");
        let menu = gio::Menu::new();
        let section = gio::Menu::new();
        section.append(Some(tr("Reload", "Neu laden")), Some("app.reload"));
        section.append(Some(tr("Open in Browser", "Im Browser öffnen")), Some("app.browser"));
        menu.append_section(None, &section);
        let section = gio::Menu::new();
        section.append(Some(tr("Preferences", "Einstellungen")), Some("app.preferences"));
        section.append(Some(tr("Quit", "Beenden")), Some("app.quit"));
        menu.append_section(None, &section);
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_end(
            &gtk::MenuButton::builder()
                .icon_name("open-menu-symbolic")
                .menu_model(&menu)
                .primary(true)
                .tooltip_text(tr("Menu", "Menü"))
                .build(),
        );

        let error = adw::StatusPage::builder().icon_name("network-offline-symbolic").build();
        error.set_child(Some(
            &gtk::Button::builder()
                .label(tr("Try Again", "Erneut versuchen"))
                .halign(gtk::Align::Center)
                .css_classes(["pill", "suggested-action"])
                .action_name("app.reload")
                .build(),
        ));
        let stack = gtk::Stack::new();
        stack.add_named(&view, Some("view"));
        stack.add_named(&error, Some("error"));
        let progress = gtk::ProgressBar::builder().valign(gtk::Align::Start).can_target(false).css_classes(["osd"]).build();
        let overlay = gtk::Overlay::builder().child(&stack).build();
        overlay.add_overlay(&progress);
        let probe = Probe::new(&overlay);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&overlay));
        let bars = adw::ToolbarView::builder().content(&toasts).build();
        bars.add_top_bar(&header);
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(p.name)
            .icon_name(p.id)
            .content(&bars)
            .default_width(settings.int("width", 1280))
            .default_height(settings.int("height", 860))
            .maximized(settings.int("maximized", 0) == 1)
            .width_request(360)
            .height_request(294)
            .build();
        let style = RefCell::new(probe.read(p.app));

        let shell: &'static Shell = Box::leak(Box::new(Shell {
            p, app: app.clone(), settings, session, context, content, window, bars, title, stack, error, toasts,
            progress, view, probe, style,
            popups: Default::default(),
            notes: Default::default(),
            unread: Cell::new(0),
            downloads: Cell::new(0),
            ready: Cell::new(false),
            failed: Cell::new(false),
            hidden_since: Cell::new(Some(Instant::now())),
            last_recycle: Cell::new(None),
            crashes: Default::default(),
            inhibit: Cell::new(0),
            hold: OnceCell::new(),
        }));
        shell.connect();
        shell
    }

    fn connect(&'static self) {
        let _ = self.hold.set(self.app.hold());
        self.actions();
        self.fullscreen(&self.view, self.window.upcast_ref(), &self.bars);
        self.wire_view(&self.view);
        self.apply_style();

        // ---- desktop style -------------------------------------------------
        let restyle = move || {
            // The new variables are in place once GTK has restyled itself.
            glib::timeout_add_local_once(Duration::from_millis(60), move || {
                *self.style.borrow_mut() = self.probe.read(self.p.app);
                self.apply_style();
            });
        };
        let manager = adw::StyleManager::default();
        manager.connect_dark_notify(move |_| restyle());
        manager.connect_accent_color_rgba_notify(move |_| restyle());
        manager.connect_high_contrast_notify(move |_| restyle());
        if let Some(s) = gtk::Settings::default() {
            s.connect_gtk_font_name_notify(move |_| restyle());
        }

        // ---- window --------------------------------------------------------
        self.window.connect_close_request(move |w| {
            let (width, height) = w.default_size();
            self.settings.set_ints(&[("width", width), ("height", height), ("maximized", w.is_maximized() as i32)]);
            if self.settings.flag("background") {
                w.set_visible(false);
            } else {
                self.app.quit();
            }
            glib::Propagation::Stop
        });
        self.window.connect_hide(move |_| self.hidden_since.set(Some(Instant::now())));
        self.window.connect_show(move |_| self.hidden_since.set(None));

        // ---- main page -----------------------------------------------------
        self.view.connect_title_notify(move |v| {
            let title = v.title().unwrap_or_default();
            debug("title", &title);
            if self.p.app == App::Teams {
                // "(3) Chat | …": chats and activity not looked at yet.
                let n = title.strip_prefix('(').and_then(|t| t.split_once(')')).and_then(|(n, _)| n.trim_end_matches('+').parse().ok());
                self.set_unread(n.unwrap_or(0));
            }
        });
        self.view.connect_estimated_load_progress_notify(move |v| self.progress.set_fraction(v.estimated_load_progress()));
        self.view.connect_is_loading_notify(move |v| self.progress.set_visible(v.is_loading()));
        self.view.connect_load_changed(move |v, e| {
            debug("load", &format!("{e:?} {}", v.uri().unwrap_or_default()));
            match e {
                LoadEvent::Started => {
                    self.ready.set(false);
                    self.failed.set(false);
                }
                LoadEvent::Committed => self.stack.set_visible_child_name("view"),
                LoadEvent::Finished if !self.failed.get() => {
                    self.ready.set(true);
                    self.push_ramp(v);
                }
                _ => {}
            }
        });
        self.view.connect_load_failed(move |_, _, uri, e| {
            // Cancelled or turned into a download: nothing went wrong.
            if e.matches(webkit::NetworkError::Cancelled) || e.matches(webkit::PolicyError::FrameLoadInterruptedByPolicyChange) {
                return true;
            }
            debug("failed", &format!("{uri}: {e}"));
            self.show_error(tr("Can’t Connect", "Keine Verbindung"), e.message());
            true
        });
        self.view.connect_web_process_terminated(move |_, reason| self.process_gone(reason));
        self.view.connect_microphone_capture_state_notify(move |_| self.capture_changed());
        self.view.connect_camera_capture_state_notify(move |_| self.capture_changed());
        self.view.connect_display_capture_state_notify(move |_| self.capture_changed());

        self.content.register_script_message_handler("unread", None);
        self.content.connect_script_message_received(Some("unread"), move |_, v| {
            if v.is_number() {
                self.set_unread(v.to_double().clamp(0.0, 99_999.0) as u32);
            }
        });

        // ---- notifications -------------------------------------------------
        self.context.connect_initialize_notification_permissions(move |c| {
            let origins: Vec<_> = links::hosts(self.p.app).iter().map(|h| webkit::SecurityOrigin::for_uri(&format!("https://{h}"))).collect();
            c.initialize_notification_permissions(&origins.iter().collect::<Vec<_>>(), &[]);
        });

        self.session.connect_download_started(move |_, d| self.download(d));

        // Back online after a failed load: try again without being asked.
        gio::NetworkMonitor::default().connect_network_changed(move |_, up| {
            if up && self.failed.get() {
                glib::timeout_add_local_once(Duration::from_secs(2), move || if self.failed.get() { self.reload() });
            }
        });
        glib::timeout_add_local(5 * MINUTE, move || {
            self.check_memory();
            glib::ControlFlow::Continue
        });
    }

    fn actions(&'static self) {
        let add = |name: &str, keys: &[&str], f: Box<dyn Fn()>| {
            let a = gio::SimpleAction::new(name, None);
            a.connect_activate(move |_, _| f());
            self.app.add_action(&a);
            self.app.set_accels_for_action(&format!("app.{name}"), keys);
        };
        add("reload", &["F5", "<Ctrl><Shift>r"], Box::new(move || self.reload()));
        add("quit", &["<Ctrl>q"], Box::new(move || self.app.quit()));
        add("preferences", &["<Ctrl>comma"], Box::new(move || self.preferences()));
        add("show", &[], Box::new(move || self.window.present()));
        add("close", &["<Ctrl>w"], Box::new(move || {
            if let Some(w) = self.app.active_window() {
                w.close();
            }
        }));
        add("browser", &[], Box::new(move || self.open_external(&self.view.uri().unwrap_or_else(|| self.p.home.into()))));
        for (name, keys, step) in [
            ("zoom-in", ["<Ctrl>plus", "<Ctrl>equal", "<Ctrl>KP_Add"], 0.1),
            ("zoom-out", ["<Ctrl>minus", "<Ctrl>minus", "<Ctrl>KP_Subtract"], -0.1),
            ("zoom-reset", ["<Ctrl>0", "<Ctrl>0", "<Ctrl>KP_0"], 0.0),
        ] {
            add(name, &keys, Box::new(move || {
                let z = if step == 0.0 { 1.0 } else { (self.view.zoom_level() + step).clamp(0.5, 3.0) };
                self.view.set_zoom_level(z);
                self.settings.set_ints(&[("zoom", (z * 100.0).round() as i32)]);
            }));
        }
        self.view.set_zoom_level(self.settings.int("zoom", 100) as f64 / 100.0);

        let string = Some(glib::VariantTy::STRING);
        let note = gio::SimpleAction::new("note", string);
        note.connect_activate(move |_, id| {
            self.window.present();
            let id = id.and_then(|v| v.str()).unwrap_or_default();
            let note = self.notes.borrow_mut().remove(id);
            if let Some(n) = note {
                n.clicked();
            }
        });
        let file = gio::SimpleAction::new("open-file", string);
        file.connect_activate(move |_, path| {
            let file = gio::File::for_path(path.and_then(|v| v.str()).unwrap_or_default());
            gtk::FileLauncher::new(Some(&file)).launch(gtk::Window::NONE, gio::Cancellable::NONE, |_| {});
        });
        let folder = gio::SimpleAction::new("open-folder", string);
        folder.connect_activate(move |_, path| {
            let file = gio::File::for_path(path.and_then(|v| v.str()).unwrap_or_default());
            gtk::FileLauncher::new(Some(&file)).open_containing_folder(gtk::Window::NONE, gio::Cancellable::NONE, |_| {});
        });
        for a in [note, file, folder] {
            self.app.add_action(&a);
        }
    }

    // -------------------------------------------------------- command line
    pub fn start(&'static self, first: bool, hidden: bool, urls: &[String]) {
        // Debug runs: how far the page got, without showing any content.
        if first && std::env::var_os("M365_DEBUG").is_some() {
            glib::timeout_add_seconds_local(4, move || {
                let code = "JSON.stringify({host:location.host,error:/something went wrong|unsupported/i.test(document.body?.innerText??''),\
                    text:document.body?.innerText.length,rows:document.querySelectorAll('[role=option],[role=treeitem],[role=listitem]').length,\
                    platform:navigator.platform,at:Math.round(performance.now()/1000)})";
                self.view.evaluate_javascript(code, None, None, gio::Cancellable::NONE, |r| {
                    debug("page", &r.map(|v| v.to_str().to_string()).unwrap_or_else(|e| e.to_string()));
                });
                glib::ControlFlow::Continue
            });
        }
        let mut present = !hidden && urls.is_empty();
        let mut page = None;
        for url in urls {
            let url = links::teams_url(url);
            match links::classify(self.p.app, &url) {
                Kind::Own => {
                    page = Some(url);
                    present = true;
                }
                Kind::Mailto if self.p.app == App::Outlook => self.compose(&url),
                Kind::Blank | Kind::Blocked => eprintln!("{}: not a link for this app: {url}", self.p.bin),
                _ => self.open_external(&url),
            }
        }
        // Debug builds can show a local file as if the app's server sent it.
        #[cfg(debug_assertions)]
        if let Some(html) = std::env::var_os("M365_FIXTURE").and_then(|f| std::fs::read_to_string(f).ok()) {
            if first {
                self.snapshots();
                self.view.load_html(&html, Some(self.p.home));
            }
            if present {
                self.window.present();
            }
            return;
        }
        match page {
            Some(url) if first => self.restore_signin(move || self.view.load_uri(&url)),
            Some(url) => self.navigate(&url),
            None if first => self.restore_signin(move || self.view.load_uri(self.p.home)),
            None => {}
        }
        if present {
            self.window.present();
        }
    }

    /// Debug builds: the window as a picture, every two seconds.
    #[cfg(debug_assertions)]
    fn snapshots(&'static self) {
        let Some(path) = std::env::var_os("M365_SNAPSHOT") else { return };
        glib::timeout_add_seconds_local(2, move || {
            let (w, h) = (self.window.width() as f64, self.window.height() as f64);
            let paintable = gtk::WidgetPaintable::new(Some(&self.window));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, w, h);
            if let (Some(node), Some(r)) = (snapshot.to_node(), self.window.renderer()) {
                let _ = r.render_texture(node, None).save_to_png(&path);
            }
            glib::ControlFlow::Continue
        });
    }

    pub fn status(&self) -> String {
        format!(
            "visible: {}\nsigned in: {}\nunread: {}\npopups: {}\nin call: {}\nweb memory: {} MiB\npalette: {}\n",
            self.window.is_visible(),
            self.ready.get() && links::on_app(self.p.app, &self.view.uri().unwrap_or_default()),
            self.unread.get(),
            self.live_popups().len(),
            self.capturing(),
            memory::web_processes(),
            { let s = self.style.borrow(); format!("dark={} bg={} accent={}", s.palette.dark, s.palette.bg, s.palette.accent) },
        )
    }

    /// The app renews its sign-in in a hidden frame, which only gets cookies
    /// marked SameSite=None. libsoup 3.8 reads those back from disk as Lax, so
    /// after a restart the frame would find nobody signed in.
    fn restore_signin(&'static self, then: impl FnOnce() + 'static) {
        let Some(jar) = self.session.cookie_manager() else { return then() };
        let manager = jar.clone();
        jar.all_cookies(gio::Cancellable::NONE, move |list| {
            glib::spawn_future_local(async move {
                let mut fixed = 0;
                for mut c in list.unwrap_or_default() {
                    let host = c.domain().unwrap_or_default().trim_start_matches('.').to_lowercase();
                    if links::signin_host(&host) && c.is_secure() && c.same_site_policy() == webkit::soup::SameSitePolicy::Lax {
                        c.set_same_site_policy(webkit::soup::SameSitePolicy::None);
                        fixed += manager.add_cookie_future(&c).await.is_ok() as u32;
                    }
                }
                debug("cookies", &format!("{fixed} sign-in cookies restored"));
                then();
            });
        });
    }

    /// Shows a page of the app, in place where the running client can do that.
    fn navigate(&'static self, url: &str) {
        let route = links::teams_route(url).filter(|_| self.ready.get() && links::on_app(App::Teams, &self.view.uri().unwrap_or_default()));
        let Some(route) = route else { return self.view.load_uri(url) };
        debug("route", &route);
        run_js(&self.view, &format!("location.hash = {}", js(&route)));
        // The client rewrites the hash once it has taken the link.
        let url = url.to_string();
        glib::timeout_add_local_once(Duration::from_secs(4), move || {
            self.view.evaluate_javascript("location.hash.startsWith('#/l/')", None, None, gio::Cancellable::NONE, move |r| {
                if r.is_ok_and(|v| v.to_boolean()) {
                    self.view.load_uri(&url);
                }
            });
        });
    }

    // -------------------------------------------------------------- links
    fn open_external(&self, url: &str) {
        debug("external", url);
        if std::env::var_os("M365_DRY_RUN").is_some() {
            return;
        }
        let toasts = self.toasts.clone();
        gtk::UriLauncher::new(url).launch(gtk::Window::NONE, gio::Cancellable::NONE, move |r| {
            if let Err(e) = r {
                toasts.add_toast(adw::Toast::new(e.message()));
            }
        });
    }

    fn open_sibling(&self, url: &str) {
        debug("sibling", url);
        let id = format!("{}.desktop", self.p.sibling);
        let info = gio::AppInfo::all().into_iter().find(|i| i.id().is_some_and(|i| i == id));
        let context = gdk::Display::default().map(|d| d.app_launch_context());
        if std::env::var_os("M365_DRY_RUN").is_none()
            && !info.is_some_and(|i| i.launch_uris(&[url], context.as_ref()).is_ok())
        {
            self.open_external(&links::teams_url(url));
        }
    }

    fn compose(&'static self, mailto: &str) {
        let url = links::compose_url(mailto, &self.view.uri().unwrap_or_default());
        let view = self.popup(None);
        view.load_uri(&url);
        if let Some(w) = view.root().and_downcast::<gtk::Window>() {
            w.present();
        }
    }

    /// Sends a link where it belongs. False: it stays in the web view.
    fn route(&'static self, url: &str) -> bool {
        let kind = links::classify(self.p.app, url);
        debug("link", &format!("{kind:?} {url}"));
        match kind {
            // A chat, channel or meeting link: the running client shows it.
            Kind::Own if self.ready.get() && links::teams_route(url).is_some() => {
                self.navigate(url);
                self.window.present();
            }
            Kind::Own | Kind::Blank | Kind::SignIn => return false,
            Kind::Sibling => self.open_sibling(url),
            Kind::Mailto if self.p.app == App::Outlook => self.compose(url),
            Kind::Mailto | Kind::External => self.open_external(url),
            Kind::Blocked => self.toasts.add_toast(adw::Toast::new(tr("This link was blocked", "Dieser Link wurde blockiert"))),
        }
        true
    }

    /// Whether the app itself is on screen, as opposed to its sign-in, whose
    /// company pages can live on any host.
    fn in_app(&self, view: &WebView) -> bool {
        links::on_app(self.p.app, &view.uri().unwrap_or_default())
    }

    /// Everything the main view and the popups share.
    fn wire_view(&'static self, view: &WebView) {
        view.connect_decide_policy(move |v, decision, kind| {
            if kind == PolicyDecisionType::Response {
                let Some(d) = decision.downcast_ref::<webkit::ResponsePolicyDecision>() else { return false };
                let attachment = d.response().and_then(|r| r.http_headers()).and_then(|h| h.one("Content-Disposition"))
                    .is_some_and(|c| c.to_lowercase().starts_with("attachment"));
                if !d.is_mime_type_supported() || attachment {
                    d.download();
                    return true;
                }
                return false;
            }
            let Some(action) = decision.downcast_ref::<webkit::NavigationPolicyDecision>().and_then(|d| d.navigation_action()) else {
                return false;
            };
            let url = action.request().and_then(|r| r.uri()).unwrap_or_default();
            let clicked = action.navigation_type() == NavigationType::LinkClicked;
            let kind_of = links::classify(self.p.app, &url);
            let leaves = match kind {
                PolicyDecisionType::NewWindowAction => self.in_app(v) || !matches!(kind_of, Kind::External),
                // Script-driven navigation is the app at work (sign-in, embedded
                // frames); only schemes no page can load are taken from it.
                _ => {
                    let web = url.starts_with("http://") || url.starts_with("https://");
                    (clicked && self.in_app(v)) || (!web && matches!(kind_of, Kind::External | Kind::Mailto | Kind::Sibling))
                }
            };
            if leaves && self.route(&url) {
                decision.ignore();
                return true;
            }
            false
        });
        view.connect_create(move |v, action| {
            let url = action.clone().request().and_then(|r| r.uri()).unwrap_or_default();
            let kind = links::classify(self.p.app, &url);
            debug("window", &format!("{kind:?} {url}"));
            // During sign-in a company's own login page may open a window.
            let signing_in = kind == Kind::External && !self.in_app(v);
            if !signing_in && self.route(&url) {
                return None;
            }
            let popup = self.popup(Some(v));
            if url.ends_with(links::SIGNIN_MARK) {
                self.finish_signin(&popup);
            }
            Some(popup.upcast())
        });
        view.connect_permission_request(move |v, r| self.permission(v, r));
        view.connect_show_notification(move |_, n| {
            self.notify(n);
            true
        });
    }

    /// Signed in again: the window goes, and the app starts over with it.
    fn finish_signin(&'static self, popup: &WebView) {
        popup.connect_load_changed(move |v, e| {
            if e == LoadEvent::Finished && links::signin_done(self.p.app, &v.uri().unwrap_or_default()) {
                let window = v.root().and_downcast::<gtk::Window>();
                glib::idle_add_local_once(move || {
                    if let Some(w) = window {
                        w.destroy();
                    }
                    self.reload();
                });
            }
        });
    }

    /// A window the page opened: a popped-out message or chat, a new mail, the
    /// sign-in. An empty one that turns out to lead outside becomes a browser
    /// tab instead and never shows.
    fn popup(&'static self, opener: Option<&WebView>) -> WebView {
        let content = webkit::UserContentManager::new();
        let builder = WebView::builder().user_content_manager(&content).settings(&web_settings(self.p));
        let view = match opener {
            Some(o) => builder.related_view(o).build(),
            None => builder.web_context(&self.context).network_session(&self.session).build(),
        };
        view.set_zoom_level(self.view.zoom_level());
        let bars = adw::ToolbarView::builder().content(&view).build();
        bars.add_top_bar(&adw::HeaderBar::new());
        let (w, h) = (self.window.width().max(1100), self.window.height().max(800));
        let window = adw::Window::builder()
            .application(&self.app)
            .title(self.p.name)
            .icon_name(self.p.id)
            .content(&bars)
            .default_width((w * 62 / 100).max(720))
            .default_height((h * 9 / 10).max(600))
            .build();
        self.popups.borrow_mut().push((view.downgrade(), content.clone()));
        self.style_view(&view, &content, None);

        // Before the first page of its own, an empty window may still leave.
        let fresh = std::rc::Rc::new(Cell::new(opener.is_some()));
        view.connect_decide_policy(glib::clone!(#[weak] window, #[strong] fresh, #[upgrade_or] false, move |_, decision, kind| {
            if !fresh.get() || kind != PolicyDecisionType::NavigationAction {
                return false;
            }
            let url = decision.downcast_ref::<webkit::NavigationPolicyDecision>()
                .and_then(|d| d.navigation_action()).and_then(|a| a.request()).and_then(|r| r.uri()).unwrap_or_default();
            match links::classify(self.p.app, &url) {
                Kind::Blank => false,
                Kind::Own | Kind::SignIn => { fresh.set(false); false }
                Kind::External if !self.in_app(&self.view) => { fresh.set(false); false }
                _ => {
                    self.route(&url);
                    decision.ignore();
                    window.destroy();
                    true
                }
            }
        }));
        self.wire_view(&view);
        view.connect_load_changed(glib::clone!(#[strong] content, move |v, e| {
            // The app's colours are for the app, not for a sign-in page.
            if e == LoadEvent::Committed {
                self.style_view(v, &content, v.uri().as_deref());
            }
        }));
        view.connect_title_notify(glib::clone!(#[weak] window, move |v| {
            window.set_title(Some(v.title().filter(|t| !t.is_empty()).as_deref().unwrap_or(self.p.name)));
        }));
        view.connect_ready_to_show(glib::clone!(#[weak] window, #[strong] fresh, move |v| {
            if !fresh.get() || links::classify(self.p.app, &v.uri().unwrap_or_default()) != Kind::Blank {
                return window.present();
            }
            // An empty window: wait a moment for where it is going.
            glib::timeout_add_local_once(Duration::from_millis(250), glib::clone!(#[weak] window, move || {
                if window.application().is_some() {
                    window.present();
                }
            }));
        }));
        // GTK ignores a close from inside close-request, where try_close()
        // answers when the page has no objection.
        view.connect_close(glib::clone!(#[weak] window, move |_| {
            glib::idle_add_local_once(glib::clone!(#[weak] window, move || window.destroy()));
        }));
        view.connect_web_process_terminated(glib::clone!(#[weak] window, move |_, _| window.destroy()));
        self.fullscreen(&view, window.upcast_ref(), &bars);
        // Let the page ask about an unsent message before the window goes.
        window.connect_close_request(glib::clone!(#[weak] view, #[upgrade_or] glib::Propagation::Proceed, move |w| {
            if w.is_visible() && view.is_web_process_responsive() && view.uri().is_some() && !w.has_css_class("closing") {
                w.add_css_class("closing");
                view.try_close();
                // Still open a moment later means the page asked to stay.
                glib::timeout_add_local_once(Duration::from_secs(2), glib::clone!(#[weak] w, move || w.remove_css_class("closing")));
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }));
        view
    }

    fn live_popups(&self) -> Vec<(WebView, webkit::UserContentManager)> {
        self.popups.borrow_mut().retain(|(v, _)| v.upgrade().is_some_and(|v| v.root().is_some()));
        self.popups.borrow().iter().filter_map(|(v, c)| Some((v.upgrade()?, c.clone()))).collect()
    }

    fn fullscreen(&self, view: &WebView, window: &gtk::Window, bars: &adw::ToolbarView) {
        view.connect_enter_fullscreen(glib::clone!(#[weak] window, #[weak] bars, #[upgrade_or] false, move |_| {
            bars.set_reveal_top_bars(false);
            window.fullscreen();
            false
        }));
        view.connect_leave_fullscreen(glib::clone!(#[weak] window, #[weak] bars, #[upgrade_or] false, move |_| {
            bars.set_reveal_top_bars(true);
            window.unfullscreen();
            false
        }));
    }

    // -------------------------------------------------------------- style
    fn apply_style(&self) {
        self.style_view(&self.view, &self.content, None);
        for (v, c) in self.live_popups() {
            self.style_view(&v, &c, v.uri().as_deref());
        }
    }

    /// Installs the desktop's colours as a user style sheet: in effect before
    /// the first paint, in every frame, and exchanged live without a reload.
    fn style_view(&self, view: &WebView, content: &webkit::UserContentManager, popup: Option<&str>) {
        use webkit::{UserContentInjectedFrames as Frames, UserScript, UserScriptInjectionTime as Time, UserStyleLevel};
        let main = std::ptr::eq(content.as_ptr(), self.content.as_ptr());
        content.remove_all_style_sheets();
        content.remove_all_scripts();
        let style = self.style.borrow();
        view.set_background_color(&style.palette.bg4.into());
        let hosts: Vec<String> = links::hosts(self.p.app).iter().map(|h| format!("https://{h}/*")).collect();
        let hosts: Vec<&str> = hosts.iter().map(String::as_str).chain(["https://*.cloud.microsoft/*", "https://*.office.net/*"]).collect();
        let foreign = popup.is_some_and(|u| !matches!(links::classify(self.p.app, u), Kind::Own | Kind::Blank));
        if self.settings.flag("theme") && !foreign {
            // An empty popup has no host to match and is only ever the app's.
            let allow: &[&str] = if main { &hosts } else { &[] };
            content.add_style_sheet(&webkit::UserStyleSheet::new(&style.css, Frames::AllFrames, UserStyleLevel::User, allow, &[]));
        }
        let mut code = include_str!("page/common.js").to_string();
        if self.p.app == App::Teams {
            code += include_str!("page/teams.js");
        }
        if self.p.app == App::Outlook {
            code += include_str!("page/outlook.js");
            code += &format!("window.__m365Ramp?.({});", self.ramp());
        }
        if !foreign {
            let allow: &[&str] = if main { &hosts } else { &[] };
            content.add_script(&UserScript::new(&code, Frames::TopFrame, Time::Start, allow, &[]));
        }
        drop(style);
        self.push_ramp(view);
    }

    fn ramp(&self) -> String {
        if self.settings.flag("theme") { theme::mail_ramp(&self.style.borrow().palette) } else { "null".into() }
    }

    fn push_ramp(&self, view: &WebView) {
        if self.p.app == App::Outlook && self.in_app(view) {
            run_js(view, &format!("window.__m365Ramp?.({})", self.ramp()));
        }
    }

    // -------------------------------------------------------- permissions
    fn permission(&'static self, view: &WebView, r: &webkit::PermissionRequest) -> bool {
        use webkit::*;
        if !self.in_app(view) {
            r.deny();
            return true;
        }
        if r.is::<NotificationPermissionRequest>() || r.is::<ClipboardPermissionRequest>() || r.is::<WebsiteDataAccessPermissionRequest>() {
            r.allow();
            return true;
        }
        // Names of cameras and microphones, for the picker in the settings.
        if r.is::<DeviceInfoPermissionRequest>() && self.p.app == App::Teams {
            r.allow();
            return true;
        }
        let Some(media) = r.downcast_ref::<UserMediaPermissionRequest>() else {
            r.deny();
            return true;
        };
        // The portal asks which screen to share. Calls are what Teams is for;
        // Outlook wants the microphone only for dictation, so it has to ask.
        if self.p.app == App::Teams || functions::user_media_permission_is_for_display_device(media) {
            r.allow();
            return true;
        }
        let dialog = adw::AlertDialog::new(
            Some(tr("Use the Microphone or Camera?", "Mikrofon oder Kamera verwenden?")),
            Some(tr("Outlook wants to record, for example to dictate a message.", "Outlook möchte aufnehmen, zum Beispiel um eine Nachricht zu diktieren.")),
        );
        dialog.add_responses(&[("deny", tr("_Deny", "_Ablehnen")), ("allow", tr("_Allow", "_Erlauben"))]);
        dialog.set_response_appearance("allow", adw::ResponseAppearance::Suggested);
        dialog.set_close_response("deny");
        let r = r.clone();
        dialog.connect_response(None, move |_, answer| if answer == "allow" { r.allow() } else { r.deny() });
        dialog.present(Some(view));
        true
    }

    // ------------------------------------------------------ notifications
    fn notify(&'static self, n: &webkit::Notification) {
        if !self.settings.flag("notifications") {
            return n.close();
        }
        // A tag replaces the earlier notification about the same thing.
        let id = n.tag().filter(|t| !t.is_empty()).map(|t| t.to_string()).unwrap_or_else(|| n.id().to_string());
        let note = gio::Notification::new(n.title().as_deref().unwrap_or(self.p.name));
        note.set_body(n.body().as_deref());
        note.set_priority(gio::NotificationPriority::High);
        note.set_default_action_and_target_value("app.note", Some(&id.to_variant()));
        self.app.send_notification(Some(&id), &note);
        n.connect_closed(glib::clone!(#[strong] id, move |n| {
            let current = self.notes.borrow().get(&id) == Some(n);
            if current {
                self.notes.borrow_mut().remove(&id);
                self.app.withdraw_notification(&id);
            }
        }));
        self.notes.borrow_mut().insert(id, n.clone());
    }

    fn set_unread(&self, n: u32) {
        if self.unread.replace(n) == n {
            return;
        }
        self.title.set_subtitle(&if n > 0 { format!("{n} {}", tr("unread", "ungelesen")) } else { String::new() });
        // The count on the dock icon (Dash to Dock, Ubuntu Dock, Plasma).
        let props = glib::VariantDict::new(None);
        props.insert("count", n as i64);
        props.insert("count-visible", n > 0);
        if let Some(bus) = self.app.dbus_connection() {
            let args = glib::Variant::tuple_from_iter([format!("application://{}.desktop", self.p.id).to_variant(), props.end()]);
            let _ = bus.emit_signal(None, &format!("/com/canonical/unity/launcherentry/{}", self.p.bin), "com.canonical.Unity.LauncherEntry", "Update", Some(&args));
        }
    }

    // ---------------------------------------------------------- downloads
    fn download(&'static self, d: &webkit::Download) {
        self.downloads.set(self.downloads.get() + 1);
        let failed = std::rc::Rc::new(Cell::new(false));
        d.connect_decide_destination(|d, name| {
            let dir = glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(|| glib::home_dir().join("Downloads"));
            let _ = std::fs::create_dir_all(&dir);
            d.set_destination(&free_path(&dir, name).to_string_lossy());
            true
        });
        d.connect_failed(glib::clone!(#[strong] failed, move |_, e| {
            failed.set(true);
            if !e.matches(webkit::DownloadError::CancelledByUser) {
                self.toasts.add_toast(adw::Toast::new(e.message()));
            }
        }));
        d.connect_finished(move |d| {
            self.downloads.set(self.downloads.get().saturating_sub(1));
            let Some(path) = d.destination().filter(|_| !failed.get()) else { return };
            let name = path.rsplit('/').next().unwrap_or_default().to_string();
            let target = path.to_variant();
            let note = gio::Notification::new(tr("Download finished", "Download abgeschlossen"));
            note.set_body(Some(&name));
            note.set_default_action_and_target_value("app.open-file", Some(&target));
            note.add_button_with_target_value(tr("Show in Folder", "Im Ordner zeigen"), "app.open-folder", Some(&target));
            self.app.send_notification(Some(&path), &note);
        });
    }

    // ------------------------------------------------- health and memory
    fn capturing(&self) -> bool {
        use webkit::MediaCaptureState::None;
        self.view.microphone_capture_state() != None || self.view.camera_capture_state() != None || self.view.display_capture_state() != None
    }

    /// In a call the screen stays on, as it would for any video player.
    fn capture_changed(&self) {
        let on = self.capturing();
        if on && self.inhibit.get() == 0 {
            self.inhibit.set(self.app.inhibit(Some(&self.window), gtk::ApplicationInhibitFlags::IDLE, Some(tr("In a call", "In einem Gespräch"))));
        } else if !on && self.inhibit.get() != 0 {
            self.app.uninhibit(self.inhibit.replace(0));
        }
    }

    /// Long sessions pile up state in the page. Once a page that nobody looks
    /// at is over the limit, its process is replaced by a fresh one -- never
    /// during a call, a download, or with a message half written.
    fn check_memory(&'static self) {
        let limit = self.settings.int("memory-limit", self.p.memory_limit) as u64;
        let idle = self.hidden_since.get().is_some_and(|t| t.elapsed() >= 10 * MINUTE);
        let rested = self.last_recycle.get().is_none_or(|t| t.elapsed() >= 60 * MINUTE);
        if limit == 0 || !idle || !rested || !self.ready.get() || self.quiet_reason().is_some() || memory::web_processes() < limit {
            return;
        }
        self.view.evaluate_javascript("window.__m365Busy ? __m365Busy() : false", None, None, gio::Cancellable::NONE, move |r| {
            if r.is_ok_and(|v| !v.to_boolean()) && !self.window.is_visible() && self.quiet_reason().is_none() {
                debug("recycle", "");
                self.last_recycle.set(Some(Instant::now()));
                self.view.terminate_web_process();
            }
        });
    }

    fn quiet_reason(&self) -> Option<&'static str> {
        if self.capturing() || self.view.is_playing_audio() {
            Some("call")
        } else if self.downloads.get() > 0 {
            Some("download")
        } else if !self.live_popups().is_empty() {
            Some("window")
        } else {
            None
        }
    }

    fn process_gone(&'static self, reason: WebProcessTerminationReason) {
        self.ready.set(false);
        self.capture_changed();
        if reason != WebProcessTerminationReason::TerminatedByApi {
            eprintln!("{}: web process gone: {reason:?}", self.p.bin);
            let mut c = self.crashes.borrow_mut();
            c.retain(|t| t.elapsed() < 2 * MINUTE);
            c.push(Instant::now());
            if c.len() > 3 {
                drop(c);
                return self.show_error(tr("The Page Keeps Crashing", "Die Seite stürzt immer wieder ab"), "");
            }
        }
        glib::timeout_add_local_once(Duration::from_millis(300), move || self.reload());
    }

    fn show_error(&self, title: &str, detail: &str) {
        self.failed.set(true);
        self.error.set_title(title);
        self.error.set_description(Some(&glib::markup_escape_text(detail)));
        self.stack.set_visible_child_name("error");
    }

    fn reload(&self) {
        match self.view.uri().filter(|u| self.in_app(&self.view) && u.starts_with("https")) {
            Some(u) if self.failed.get() => self.view.load_uri(&u),
            Some(_) => self.view.reload(),
            None => self.view.load_uri(self.p.home),
        }
    }

    // -------------------------------------------------------- preferences
    fn preferences(&'static self) {
        let row = |title: &str, sub: &str, on: bool, f: Box<dyn Fn(bool)>| {
            let r = adw::SwitchRow::builder().title(title).subtitle(sub).active(on).build();
            r.connect_active_notify(move |r| f(r.is_active()));
            r
        };
        let flag = |key: &'static str| self.settings.flag(key);
        let general = adw::PreferencesGroup::new();
        general.add(&row(
            tr("Run in the Background", "Im Hintergrund laufen"),
            tr("Closing the window keeps notifications coming", "Benachrichtigungen kommen auch bei geschlossenem Fenster"),
            flag("background"),
            Box::new(move |v| self.settings.set_flag("background", v)),
        ));
        general.add(&row(
            tr("Start at Login", "Beim Anmelden starten"),
            tr("Starts hidden", "Startet unsichtbar"),
            self.settings.autostart(),
            Box::new(move |v| self.settings.set_autostart(v)),
        ));
        general.add(&row(
            tr("Notifications", "Benachrichtigungen"), "", flag("notifications"),
            Box::new(move |v| self.settings.set_flag("notifications", v)),
        ));
        general.add(&row(
            tr("Use Desktop Colors", "Desktop-Farben verwenden"),
            tr("Accent, surfaces and font follow the system", "Akzent, Flächen und Schrift folgen dem System"),
            flag("theme"),
            Box::new(move |v| {
                self.settings.set_flag("theme", v);
                self.apply_style();
            }),
        ));
        let limit = adw::SpinRow::with_range(0.0, 8192.0, 128.0);
        limit.set_title(tr("Memory Limit (MiB)", "Speichergrenze (MiB)"));
        limit.set_subtitle(tr("A hidden page above it is restarted; 0 turns this off", "Darüber wird die unsichtbare Seite neu gestartet; 0 schaltet das ab"));
        limit.set_value(self.settings.int("memory-limit", self.p.memory_limit) as f64);
        limit.connect_value_notify(move |r| self.settings.set_ints(&[("memory-limit", r.value() as i32)]));
        let memory = adw::PreferencesGroup::new();
        memory.add(&limit);
        let page = adw::PreferencesPage::new();
        page.add(&general);
        page.add(&memory);
        let dialog = adw::PreferencesDialog::new();
        dialog.add(&page);
        dialog.present(Some(&self.window));
    }
}

/// "report.pdf", then "report (1).pdf", … inside `dir`, whatever the server
/// called the file.
fn free_path(dir: &std::path::Path, suggested: &str) -> PathBuf {
    let name = suggested.rsplit(['/', '\\']).next().unwrap_or("").trim_start_matches('.').trim();
    let name = if name.is_empty() { "download" } else { name };
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (0..)
        .map(|i| dir.join(if i == 0 { name.to_string() } else { format!("{stem} ({i}){ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_literals_cannot_break_out() {
        assert_eq!(js("a\"b\\c</script>\n"), "\"a\\\"b\\\\c\\u003c/script>\\u000a\"");
    }

    #[test]
    fn download_names_stay_in_the_folder() {
        let d = std::path::Path::new("/nonexistent");
        assert_eq!(free_path(d, "../../.bashrc"), d.join("bashrc"));
        assert_eq!(free_path(d, "..\\x\\report.pdf"), d.join("report.pdf"));
        assert_eq!(free_path(d, ""), d.join("download"));
    }
}
