//! Where a link belongs. The app keeps its own pages and the sign-in,
//! the sibling app gets its links, everything else goes to the desktop.

use crate::App;
use gtk::glib;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind {
    /// A page of this app.
    Own,
    /// An empty window the page fills itself.
    Blank,
    SignIn,
    /// A page of the other app of the pair.
    Sibling,
    Mailto,
    /// For the default browser or the scheme's handler.
    External,
    /// A scheme no web page should reach (file:, javascript:, …).
    Blocked,
}

pub const TEAMS_HOSTS: &[&str] = &["teams.microsoft.com", "teams.cloud.microsoft", "teams.live.com"];

// Exact hosts, not suffixes: Safe Links live under
// *.safelinks.protection.outlook.com and belong in the browser.
pub const OUTLOOK_HOSTS: &[&str] = &[
    "outlook.cloud.microsoft", "outlook.office.com", "outlook.office365.com", "outlook.live.com",
    "outlook.com", "www.outlook.com", "outlook.office365.us",
];

const SIGNIN: &[&str] = &[
    "login.microsoftonline.com", "login.microsoft.com", "login.live.com", "login.windows.net",
    "account.live.com", "account.microsoft.com", "msauth.net", "msftauth.net",
    "microsoftazuread-sso.com", "login.microsoftonline.us", "mysignins.microsoft.com",
];

const HANDOFF: &[&str] = &["http", "https", "tel", "sip", "sips", "callto", "webcal", "geo", "ms-word",
    "ms-excel", "ms-powerpoint", "onenote", "zoommtg"];

pub fn hosts(app: App) -> &'static [&'static str] {
    match app {
        App::Teams => TEAMS_HOSTS,
        App::Outlook => OUTLOOK_HOSTS,
    }
}

struct Parts {
    scheme: String,
    host: String,
    path: String,
    query: String,
}

fn parse(url: &str) -> Option<Parts> {
    let u = glib::Uri::parse(url, glib::UriFlags::ENCODED | glib::UriFlags::PARSE_RELAXED).ok()?;
    Some(Parts {
        scheme: u.scheme().to_lowercase(),
        host: u.host().map(|h| h.to_lowercase()).unwrap_or_default(),
        path: u.path().to_string(),
        query: u.query().map(|q| q.to_string()).unwrap_or_default(),
    })
}

fn is_signin(p: &Parts) -> bool {
    signin_host(&p.host)
}

pub fn signin_host(host: &str) -> bool {
    SIGNIN.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|r| r.ends_with('.')))
}

/// The fragment page/teams.js marks its own sign-in window with.
pub const SIGNIN_MARK: &str = "#gnoteams-signin";

/// Where Microsoft sends the browser once a sign-in is through.
pub fn signin_done(app: App, url: &str) -> bool {
    parse(url).is_some_and(|p| is_app(&p, app) && p.path == "/v2/authv2")
}

fn is_app(p: &Parts, app: App) -> bool {
    p.scheme == "https" && hosts(app).contains(&p.host.as_str())
}

/// Whether `url` is served by the app itself.
pub fn on_app(app: App, url: &str) -> bool {
    parse(url).is_some_and(|p| is_app(&p, app))
}

/// Teams' marketing pages share its host; only these paths are the client.
fn teams_path(path: &str) -> bool {
    matches!(path.split('/').nth(1).unwrap_or(""), "" | "l" | "meet" | "v2" | "_" | "dl")
}

pub fn classify(app: App, url: &str) -> Kind {
    if url.is_empty() || url == "about:blank" || url == "about:srcdoc" {
        return Kind::Blank;
    }
    let Some(p) = parse(url) else { return Kind::Blocked };
    let own = |a: App| if a == app { Kind::Own } else { Kind::Sibling };
    match p.scheme.as_str() {
        "blob" => Kind::Blank,
        "mailto" => Kind::Mailto,
        "msteams" => own(App::Teams),
        "https" if is_app(&p, App::Outlook) => own(App::Outlook),
        "https" if is_app(&p, App::Teams) && teams_path(&p.path) => own(App::Teams),
        "https" if is_signin(&p) => Kind::SignIn,
        s if HANDOFF.contains(&s) => Kind::External,
        _ => Kind::Blocked,
    }
}

fn esc(s: &str) -> String {
    glib::Uri::escape_string(s, None, false).to_string()
}

fn unesc(s: &str) -> String {
    glib::Uri::unescape_string(s, None::<&str>).map(|s| s.to_string()).unwrap_or_else(|| s.to_string())
}

/// `msteams:/l/…` is the same path on the web client.
pub fn teams_url(url: &str) -> String {
    match url.get(..8) {
        Some(s) if s.eq_ignore_ascii_case("msteams:") => {
            format!("https://teams.microsoft.com/{}", url[8..].trim_start_matches('/'))
        }
        _ => url.to_string(),
    }
}

/// The hash the running Teams client opens in place, without a reload.
pub fn teams_route(url: &str) -> Option<String> {
    let p = parse(url)?;
    if !is_app(&p, App::Teams) || !p.path.starts_with("/l/") {
        return None;
    }
    let mut route = format!("#{}", unesc(&p.path));
    let mut query = p.query.clone();
    if p.path.to_lowercase().starts_with("/l/meetup-join/") && !query.contains("anon=") {
        query += if query.is_empty() { "anon=true" } else { "&anon=true" };
    }
    if !query.is_empty() {
        route += "?";
        route += &query;
    }
    Some(route)
}

/// mailto: (RFC 6068) as Outlook's own compose link.
pub fn compose_url(mailto: &str, origin: &str) -> String {
    let rest = mailto.get(7..).unwrap_or("");
    let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut f: [(&str, Vec<String>); 5] = ["to", "cc", "bcc", "subject", "body"].map(|k| (k, vec![]));
    if !to.is_empty() {
        f[0].1.push(unesc(to).replace(',', ";"));
    }
    for (k, v) in query.split('&').filter_map(|kv| kv.split_once('=')) {
        let k = k.to_lowercase();
        if let Some((name, list)) = f.iter_mut().find(|(n, _)| *n == k) {
            let v = unesc(v);
            list.push(if matches!(*name, "subject" | "body") { v } else { v.replace(',', ";") });
        }
    }
    let query: Vec<String> = f
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{k}={}", esc(&v.join(if *k == "body" { "\n" } else { ";" }))))
        .collect();
    let host = parse(origin).filter(|p| is_app(p, App::Outlook)).map(|p| p.host);
    let host = host.as_deref().unwrap_or("outlook.office.com");
    let path = if host == "outlook.live.com" { "/mail/0/deeplink/compose" } else { "/mail/deeplink/compose" };
    format!("https://{host}{path}?{}", query.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes() {
        use App::*;
        for (app, url, want) in [
            (Outlook, "https://outlook.office.com/mail/", Kind::Own),
            (Outlook, "https://OUTLOOK.office.com/mail/", Kind::Own),
            (Outlook, "http://outlook.office.com/mail/", Kind::External),
            (Outlook, "https://eur01.safelinks.protection.outlook.com/?url=x", Kind::External),
            (Outlook, "https://outlook.office.com.evil.example/", Kind::External),
            (Outlook, "https://outlook.office.com@evil.example/", Kind::External),
            (Outlook, "https://teams.microsoft.com/l/meetup-join/x", Kind::Sibling),
            (Outlook, "https://teams.microsoft.com/meet/123?p=a", Kind::Sibling),
            (Outlook, "msteams:/l/meetup-join/x", Kind::Sibling),
            (Outlook, "mailto:a@b.c", Kind::Mailto),
            (Outlook, "about:blank", Kind::Blank),
            (Outlook, "https://login.microsoftonline.com/common/oauth2", Kind::SignIn),
            (Outlook, "https://evillogin.microsoftonline.com/", Kind::External),
            (Outlook, "https://contoso.sharepoint.com/x", Kind::External),
            (Outlook, "file:///etc/passwd", Kind::Blocked),
            (Outlook, "javascript:alert(1)", Kind::Blocked),
            (Outlook, "data:text/html,x", Kind::Blocked),
            (Teams, "https://teams.microsoft.com/v2/", Kind::Own),
            (Teams, "https://teams.microsoft.com/downloads", Kind::External),
            (Teams, "https://outlook.office.com/calendar/", Kind::Sibling),
            (Teams, "https://example.com/", Kind::External),
        ] {
            assert_eq!(classify(app, url), want, "{app:?} {url}");
        }
    }

    #[test]
    fn signin() {
        assert!(signin_host("login.microsoftonline.com"));
        assert!(signin_host("autologon.microsoftazuread-sso.com"));
        assert!(!signin_host("evillogin.microsoftonline.com.example"));
        assert!(signin_done(App::Teams, "https://teams.cloud.microsoft/v2/authv2#code=x"));
        assert!(!signin_done(App::Teams, "https://teams.cloud.microsoft/v2/"));
        assert!(!signin_done(App::Teams, "https://evil.example/v2/authv2"));
    }

    #[test]
    fn deep_links() {
        assert_eq!(teams_url("msteams:/l/chat/0"), "https://teams.microsoft.com/l/chat/0");
        assert_eq!(
            teams_route("https://teams.microsoft.com/l/meetup-join/19%3ax%40thread.v2/0?context=%7b%7d").unwrap(),
            "#/l/meetup-join/19:x@thread.v2/0?context=%7B%7D&anon=true"
        );
        assert_eq!(teams_route("https://teams.microsoft.com/v2/"), None);
        assert_eq!(teams_route("https://evil.example/l/chat"), None);
    }

    #[test]
    fn mailto() {
        assert_eq!(
            compose_url("mailto:a@x.at,b@y.at?cc=c@z.at&subject=Hi%20%26%20you&body=L1%0AL2", ""),
            "https://outlook.office.com/mail/deeplink/compose?to=a%40x.at%3Bb%40y.at&cc=c%40z.at&subject=Hi%20%26%20you&body=L1%0AL2"
        );
        assert!(compose_url("mailto:a@x.at", "https://outlook.live.com/mail/0/").starts_with("https://outlook.live.com/mail/0/deeplink"));
    }
}
