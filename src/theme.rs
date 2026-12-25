//! The desktop's palette, read live from libadwaita: light/dark, the accent
//! colour and any user gtk.css all end up in the same CSS variables, so the
//! web content follows whatever the rest of the desktop shows.

use crate::{App, tokens};
use gtk::prelude::*;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

const fn c(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}
pub const BLACK: Color = c(0.0, 0.0, 0.0, 1.0);
pub const WHITE: Color = c(1.0, 1.0, 1.0, 1.0);
pub const CLEAR: Color = c(0.0, 0.0, 0.0, 0.0);

impl From<gtk::gdk::RGBA> for Color {
    fn from(v: gtk::gdk::RGBA) -> Self {
        c(v.red(), v.green(), v.blue(), v.alpha())
    }
}
impl From<Color> for gtk::gdk::RGBA {
    fn from(v: Color) -> Self {
        gtk::gdk::RGBA::new(v.r, v.g, v.b, v.a)
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", byte(self.r), byte(self.g), byte(self.b))?;
        if self.a < 1.0 { write!(f, "{:02x}", byte(self.a)) } else { Ok(()) }
    }
}

/// Blend from `a` (t = 0) to `b` (t = 1).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |x: f32, y: f32| x + (y - x) * t;
    c(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), 1.0)
}

pub fn alpha(v: Color, a: f32) -> Color {
    Color { a, ..v }
}

/// A translucent colour as it looks on top of `under`.
fn over(top: Color, under: Color) -> Color {
    mix(under, top, top.a)
}

fn luminance(v: Color) -> f32 {
    let ch = |x: f32| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    0.2126 * ch(v.r) + 0.7152 * ch(v.g) + 0.0722 * ch(v.b)
}

pub fn contrast(a: Color, b: Color) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The first candidate that reads well (4.5:1) on `bg`, else the best one.
pub fn readable_on(bg: Color, candidates: &[Color]) -> Color {
    let best = |x: &&Color, y: &&Color| contrast(bg, **x).total_cmp(&contrast(bg, **y));
    *candidates
        .iter()
        .find(|v| contrast(bg, **v) >= 4.5)
        .or_else(|| candidates.iter().max_by(best))
        .unwrap_or(&BLACK)
}

/// `color`, moved towards `toward` until it reads on `surface`.
pub fn readable_shade(color: Color, surface: Color, toward: Color, min: f32) -> Color {
    (0..=20)
        .map(|i| mix(color, toward, i as f32 * 0.05))
        .find(|v| contrast(*v, surface) >= min)
        .unwrap_or(toward)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Fluent's surfaces: `bg` carries content, bg2..bg5 are the frame around
    /// it, `bg6` is raised, `canvas` lies behind Teams' message bubbles.
    pub bg: Color,
    pub bg2: Color,
    pub bg3: Color,
    pub bg4: Color,
    pub bg5: Color,
    pub bg6: Color,
    pub canvas: Color,
    pub card: Color,
    pub fg: Color,
    pub fg2: Color,
    pub fg3: Color,
    pub fg4: Color,
    pub disabled: Color,
    pub selection: Color,
    pub accent: Color,
    pub brand_hover: Color,
    pub brand_pressed: Color,
    pub brand_soft: Color,
    /// Filled controls: the accent as libadwaita fills buttons with it.
    pub fill: Color,
    pub fill_hover: Color,
    pub fill_pressed: Color,
    pub on_brand: Color,
    pub red: Color,
    pub green: Color,
    pub yellow: Color,
    pub orange: Color,
    pub blue: Color,
    pub purple: Color,
}

/// What is read from libadwaita, in the order of `VARS`.
pub const VARS: [&str; 17] = [
    "window-bg-color", "window-fg-color", "view-bg-color", "view-fg-color",
    "headerbar-bg-color", "sidebar-bg-color", "secondary-sidebar-bg-color", "card-bg-color",
    "popover-bg-color", "accent-bg-color", "accent-fg-color", "accent-color",
    "error-color", "success-color", "warning-color", "accent-blue", "accent-purple",
];

impl Palette {
    pub fn new(v: &[Color; 17], dark: bool, app: App) -> Self {
        let [window, window_fg, view, view_fg, header, sidebar, sidebar2, card, popover,
            accent_bg, accent_fg, accent_text, red, green, yellow, blue, purple] = *v;
        let window = over(window, if dark { BLACK } else { WHITE });
        let view = over(view, window);
        let [header, sidebar, sidebar2, popover] = [header, sidebar, sidebar2, popover].map(|x| over(x, window));
        // Teams draws bubbles in `bg` on top of `canvas`; the two must differ.
        // Outlook's `bg` is the page itself.
        let (bg, canvas) = match app {
            App::Teams => (over(card, window), window),
            App::Outlook => (view, view),
        };
        let fg = over(match app { App::Teams => window_fg, App::Outlook => view_fg }, bg);
        // The filled accent is tuned for white text on it; as text or a thin
        // line it has to read on the page instead.
        let accent = readable_shade(over(accent_text, bg), bg, fg, 3.5);
        let fill = over(accent_bg, bg);
        let step = if dark { WHITE } else { BLACK };
        Palette {
            dark,
            bg,
            bg2: sidebar2,
            bg3: sidebar2,
            bg4: sidebar,
            bg5: header,
            bg6: popover,
            canvas,
            card: over(card, bg),
            fg,
            fg2: mix(fg, bg, 0.14),
            fg3: mix(fg, bg, 0.32),
            fg4: mix(fg, bg, 0.42),
            disabled: mix(fg, bg, 0.62),
            selection: mix(accent_bg, bg, 0.78),
            accent,
            brand_hover: mix(accent, step, 0.1),
            brand_pressed: mix(accent, step, 0.2),
            brand_soft: mix(accent, step, 0.15),
            fill,
            fill_hover: mix(fill, WHITE, 0.1),
            fill_pressed: mix(fill, BLACK, 0.2),
            on_brand: if contrast(accent_fg, fill) >= 3.0 { accent_fg } else { readable_on(fill, &[BLACK, WHITE]) },
            red,
            green,
            yellow,
            orange: mix(yellow, red, 0.4),
            blue,
            purple,
        }
    }
}

pub struct Style {
    pub palette: Palette,
    pub css: String,
}

/// Reads the variables above through widgets that use them as their colour,
/// which is the one way that also honours a user's gtk.css.
pub struct Probe(Vec<gtk::Widget>);

impl Probe {
    pub fn new(parent: &gtk::Overlay) -> Self {
        let mut css = String::new();
        let widgets = VARS
            .iter()
            .map(|name| {
                css += &format!(".m365-{name}{{color:var(--{name});}}");
                let w = gtk::Box::builder().can_target(false).visible(false).css_classes([format!("m365-{name}")]).build();
                parent.add_overlay(&w);
                w.upcast()
            })
            .collect();
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        if let Some(d) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&d, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        Probe(widgets)
    }

    pub fn read(&self, app: App) -> Style {
        let mut v = [BLACK; 17];
        for (slot, w) in v.iter_mut().zip(&self.0) {
            *slot = w.color().into();
        }
        let palette = Palette::new(&v, adw::StyleManager::default().is_dark(), app);
        let font = gtk::Settings::default()
            .and_then(|s| s.gtk_font_name())
            .and_then(|n| gtk::pango::FontDescription::from_string(&n).family())
            .unwrap_or_else(|| "sans-serif".into());
        let css = stylesheet(&palette, &font);
        Style { palette, css }
    }
}

const ROOTS: &str = ":root,body,.fui-FluentProvider,[class*=\"fui-FluentProvider\"]";
/// Message bodies and the editor keep the sender's look, not the UI font.
const CONTENT: &str = "[id^=\"UniqueMessageBody\"],[id^=\"editorParent\"] [contenteditable=\"true\"]";

pub fn stylesheet(p: &Palette, font: &str) -> String {
    let font: String = font.chars().filter(|c| !"\"\\{};<>\n".contains(*c)).collect();
    let mode = if p.dark { "dark" } else { "light" };
    let (thumb, thumb_hover) = (alpha(p.fg, 0.25), alpha(p.fg, 0.4));
    // Radii follow libadwaita: 6 px controls, 9 px buttons, 12 px cards.
    format!(
        "{ROOTS}{{{tokens}\
         --fontFamilyBase:\"{font}\",system-ui,sans-serif!important;\
         --fontFamilyNumeric:\"{font}\",system-ui,sans-serif!important;\
         --borderRadiusSmall:4px!important;--borderRadiusMedium:6px!important;\
         --borderRadiusLarge:9px!important;--borderRadiusXLarge:12px!important}}\
         html,body{{background-color:{bg}!important;color:{fg};color-scheme:{mode}}}\
         body{{font-family:var(--fontFamilyBase)!important}}\
         {CONTENT}{{font-family:Aptos,Calibri,\"Segoe UI\",Arial,Helvetica,sans-serif!important}}\
         ::-webkit-scrollbar{{width:8px;height:8px}}\
         ::-webkit-scrollbar-track{{background:transparent}}\
         ::-webkit-scrollbar-thumb{{background:{thumb};border-radius:4px}}\
         ::-webkit-scrollbar-thumb:hover{{background:{thumb_hover}}}\
         ::selection{{background:{sel}}}\
         .ui-alert{{background-color:{alert}!important;color:{fg}!important}}",
        tokens = tokens::fluent(p),
        bg = p.bg4,
        fg = p.fg,
        sel = alpha(p.accent, 0.35),
        alert = mix(p.accent, p.bg, 0.82),
    )
}

/// The ramp the Outlook page script maps converted mail colours onto.
pub fn mail_ramp(p: &Palette) -> String {
    if !p.dark {
        return "null".into();
    }
    let t = |v: Color| format!("[{},{},{}]", byte(v.r), byte(v.g), byte(v.b));
    format!("{{bg:{},fg:{}}}", t(p.bg), t(p.fg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Color {
        gtk::gdk::RGBA::parse(s).unwrap().into()
    }
    fn vars(s: [&str; 17]) -> [Color; 17] {
        s.map(hex)
    }
    fn dark() -> [Color; 17] {
        vars(["#222226", "#fff", "#1d1d20", "#fff", "#2e2e32", "#2e2e32", "#28282c", "rgba(255,255,255,0.08)",
            "#36363a", "#9141ac", "#fff", "#dc8add", "#ff938c", "#78e9ab", "#ffc252", "#3584e4", "#9141ac"])
    }
    fn light() -> [Color; 17] {
        vars(["#fafafb", "rgba(0,0,6,0.8)", "#fff", "rgba(0,0,6,0.8)", "#fff", "#ebebed", "#f3f3f5", "#fff",
            "#fff", "#c88800", "#fff", "#905300", "#c30000", "#007c3d", "#905400", "#3584e4", "#9141ac"])
    }

    #[test]
    fn text_is_readable_everywhere() {
        for (v, d) in [(dark(), true), (light(), false)] {
            for app in [App::Teams, App::Outlook] {
                let p = Palette::new(&v, d, app);
                for bg in [p.bg, p.bg2, p.bg4, p.bg5, p.bg6, p.canvas, p.card] {
                    assert!(contrast(p.fg, bg) > 7.0, "fg on {bg}");
                    assert!(contrast(p.fg3, bg) > 3.5, "fg3 on {bg}: {}", contrast(p.fg3, bg));
                }
                assert!(contrast(p.accent, p.bg) >= 3.5);
                assert!(contrast(p.on_brand, p.fill) >= 3.0);
            }
        }
    }

    #[test]
    fn teams_bubbles_stand_out() {
        for (v, d) in [(dark(), true), (light(), false)] {
            let p = Palette::new(&v, d, App::Teams);
            assert_ne!(p.bg.to_string(), p.canvas.to_string());
        }
    }

    #[test]
    fn stylesheet_is_well_formed() {
        let css = stylesheet(&Palette::new(&dark(), true, App::Outlook), "Evil\"};x{");
        assert_eq!(css.matches('{').count(), css.matches('}').count());
        assert!(css.contains("--colorNeutralBackground1:#1d1d20!important"));
        assert!(css.contains("\"Evilx\""));
    }
}
