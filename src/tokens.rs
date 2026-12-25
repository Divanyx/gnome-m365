//! Fluent design tokens derived from the desktop palette. Both Teams and
//! Outlook paint nearly everything from these CSS custom properties, so
//! redefining them restyles the apps without touching their markup.

use crate::theme::{BLACK, CLEAR, Color, Palette, WHITE, alpha, mix, readable_on, readable_shade};

pub struct Tokens(pub String);

impl Tokens {
    fn set(&mut self, name: &str, c: Color) {
        use std::fmt::Write;
        let _ = write!(self.0, "--{name}:{c}!important;");
    }
}

pub fn fluent(p: &Palette) -> String {
    let mut t = Tokens(String::with_capacity(20_000));
    let (fg, bg, accent) = (p.fg, p.bg, p.accent);
    let raise = |c, k| mix(c, fg, k);
    let inverted = mix(fg, bg, 0.08);
    let brand_inverted = readable_shade(accent, inverted, bg, 4.5);

    for (n, base) in [("1", bg), ("2", p.bg2), ("3", p.bg3), ("4", p.bg4), ("5", p.bg5), ("7", p.bg6)] {
        t.set(&format!("colorNeutralBackground{n}"), base);
        for (state, k) in [("Hover", 0.05), ("Pressed", 0.09), ("Selected", 0.07)] {
            t.set(&format!("colorNeutralBackground{n}{state}"), raise(base, k));
        }
    }
    for (n, c) in [("Success", p.green), ("Warning", p.yellow), ("Danger", p.red)] {
        for (part, v) in [
            ("Background1", mix(c, bg, 0.85)),
            ("Background2", mix(c, bg, 0.7)),
            ("Background3", c),
            ("Foreground1", c),
            ("Foreground2", mix(c, fg, 0.3)),
            ("Foreground3", c),
            ("ForegroundInverted", readable_on(c, &[bg, fg, BLACK, WHITE])),
            ("BorderActive", c),
            ("Border1", mix(c, bg, 0.6)),
            ("Border2", c),
        ] {
            t.set(&format!("colorStatus{n}{part}"), v);
        }
    }
    for i in 1..=4 {
        for (n, a) in [
            ("colorTeamsButtonCompositeFocusShadow", 0.08),
            ("colorTeamsButtonCompositeHoverShadow", 0.05),
            ("colorTeamsCompositeActiveShadow", 0.08),
            ("colorTeamsCompositeHoverShadow", 0.03),
        ] {
            t.set(&format!("{n}{i}"), alpha(accent, a));
        }
    }
    for n in [10, 20, 40, 50] {
        t.set(&format!("blackTranslucent{n}"), alpha(fg, n as f32 / 100.0));
    }
    for n in [40, 50, 65, 70, 90] {
        t.set(&format!("whiteTranslucent{n}"), alpha(bg, n as f32 / 100.0));
    }

    t.set("colorNeutralForeground1", fg);
    t.set("colorNeutralForeground1Hover", fg);
    t.set("colorNeutralForeground1Pressed", fg);
    t.set("colorNeutralForeground1Selected", fg);
    t.set("colorNeutralForeground2", p.fg2);
    t.set("colorNeutralForeground2Hover", fg);
    t.set("colorNeutralForeground2Pressed", fg);
    t.set("colorNeutralForeground2Selected", fg);
    t.set("colorNeutralForeground2BrandHover", accent);
    t.set("colorNeutralForeground2BrandPressed", p.brand_pressed);
    t.set("colorNeutralForeground2BrandSelected", accent);
    t.set("colorNeutralForeground3", p.fg3);
    t.set("colorNeutralForeground3Hover", p.fg2);
    t.set("colorNeutralForeground3Pressed", p.fg2);
    t.set("colorNeutralForeground3Selected", p.fg2);
    t.set("colorNeutralForeground3BrandHover", accent);
    t.set("colorNeutralForeground3BrandPressed", p.brand_pressed);
    t.set("colorNeutralForeground3BrandSelected", accent);
    t.set("colorNeutralForeground4", p.fg4);
    t.set("colorNeutralForeground5", p.fg4);
    t.set("colorNeutralForeground5Hover", p.fg3);
    t.set("colorNeutralForeground5Pressed", p.fg3);
    t.set("colorNeutralForeground5Selected", p.fg3);
    t.set("colorNeutralForegroundDisabled", p.disabled);
    t.set("colorNeutralForegroundInvertedDisabled", alpha(bg, 0.4));
    t.set("colorNeutralForeground1Static", fg);
    t.set("colorNeutralForegroundInverted", bg);
    t.set("colorNeutralForegroundInvertedHover", bg);
    t.set("colorNeutralForegroundInvertedPressed", bg);
    t.set("colorNeutralForegroundInvertedSelected", bg);
    t.set("colorNeutralForegroundInverted2", bg);
    t.set("colorNeutralForegroundOnBrand", p.on_brand);
    t.set("colorNeutralForegroundStaticInverted", WHITE);
    t.set("colorNeutralForegroundInvertedLink", bg);
    t.set("colorNeutralForegroundInvertedLinkHover", bg);
    t.set("colorNeutralForegroundInvertedLinkPressed", bg);
    t.set("colorNeutralForegroundInvertedLinkSelected", bg);
    t.set("colorBrandForegroundLink", accent);
    t.set("colorBrandForegroundLinkHover", p.brand_hover);
    t.set("colorBrandForegroundLinkPressed", p.brand_pressed);
    t.set("colorBrandForegroundLinkSelected", accent);
    t.set("colorNeutralForeground2Link", p.fg2);
    t.set("colorNeutralForeground2LinkHover", fg);
    t.set("colorNeutralForeground2LinkPressed", fg);
    t.set("colorNeutralForeground2LinkSelected", fg);
    t.set("colorCompoundBrandForeground1", accent);
    t.set("colorCompoundBrandForeground1Hover", p.brand_hover);
    t.set("colorCompoundBrandForeground1Pressed", p.brand_pressed);
    t.set("colorBrandForeground1", accent);
    t.set("colorBrandForeground2", p.brand_soft);
    t.set("colorBrandForeground2Hover", p.brand_hover);
    t.set("colorBrandForeground2Pressed", p.brand_pressed);
    t.set("colorBrandForegroundInverted", brand_inverted);
    t.set("colorBrandForegroundInvertedHover", mix(brand_inverted, bg, 0.15));
    t.set("colorBrandForegroundInvertedPressed", mix(brand_inverted, bg, 0.3));
    t.set("colorBrandForegroundOnLight", accent);
    t.set("colorBrandForegroundOnLightHover", p.brand_hover);
    t.set("colorBrandForegroundOnLightPressed", p.brand_pressed);
    t.set("colorBrandForegroundOnLightSelected", accent);
    t.set("colorNeutralBackground6", p.bg6);
    t.set("colorNeutralBackground8", p.bg6);
    t.set("colorNeutralBackgroundInverted", inverted);
    t.set("colorNeutralBackgroundInvertedHover", mix(fg, bg, 0.14));
    t.set("colorNeutralBackgroundInvertedPressed", mix(fg, bg, 0.2));
    t.set("colorNeutralBackgroundInvertedSelected", mix(fg, bg, 0.16));
    t.set("colorNeutralBackgroundStatic", raise(bg, 0.15));
    t.set("colorNeutralBackgroundAlpha", alpha(bg, 0.5));
    t.set("colorNeutralBackgroundAlpha2", alpha(bg, 0.8));
    t.set("colorSubtleBackground", CLEAR);
    t.set("colorSubtleBackgroundHover", alpha(fg, 0.08));
    t.set("colorSubtleBackgroundPressed", alpha(fg, 0.12));
    t.set("colorSubtleBackgroundSelected", p.selection);
    t.set("colorSubtleBackgroundLightAlphaHover", alpha(fg, 0.08));
    t.set("colorSubtleBackgroundLightAlphaPressed", alpha(fg, 0.12));
    t.set("colorSubtleBackgroundLightAlphaSelected", CLEAR);
    t.set("colorSubtleBackgroundInverted", CLEAR);
    t.set("colorSubtleBackgroundInvertedHover", alpha(bg, 0.1));
    t.set("colorSubtleBackgroundInvertedPressed", alpha(bg, 0.3));
    t.set("colorSubtleBackgroundInvertedSelected", alpha(bg, 0.2));
    t.set("colorTransparentBackground", CLEAR);
    t.set("colorTransparentBackgroundHover", alpha(fg, 0.06));
    t.set("colorTransparentBackgroundPressed", alpha(fg, 0.1));
    t.set("colorTransparentBackgroundSelected", alpha(fg, 0.08));
    t.set("colorNeutralBackgroundDisabled", raise(bg, 0.06));
    t.set("colorNeutralBackgroundDisabled2", raise(bg, 0.03));
    t.set("colorNeutralBackgroundInvertedDisabled", alpha(bg, 0.1));
    t.set("colorNeutralStencil1", raise(bg, 0.12));
    t.set("colorNeutralStencil2", raise(bg, 0.06));
    t.set("colorNeutralStencil1Alpha", alpha(fg, 0.12));
    t.set("colorNeutralStencil2Alpha", alpha(fg, 0.06));
    t.set("colorBackgroundOverlay", alpha(BLACK, 0.5));
    t.set("colorScrollbarOverlay", alpha(fg, 0.35));
    t.set("colorBrandBackground", p.fill);
    t.set("colorBrandBackgroundHover", p.fill_hover);
    t.set("colorBrandBackgroundPressed", p.fill_pressed);
    t.set("colorBrandBackgroundSelected", p.fill_hover);
    t.set("colorCompoundBrandBackground", p.fill);
    t.set("colorCompoundBrandBackgroundHover", p.fill_hover);
    t.set("colorCompoundBrandBackgroundPressed", p.fill_pressed);
    t.set("colorBrandBackgroundStatic", p.fill);
    t.set("colorBrandBackground2", mix(accent, bg, 0.82));
    t.set("colorBrandBackground2Hover", mix(accent, bg, 0.75));
    t.set("colorBrandBackground2Pressed", mix(accent, bg, 0.68));
    t.set("colorBrandBackground3Static", mix(accent, bg, 0.5));
    t.set("colorBrandBackground4Static", mix(accent, bg, 0.3));
    t.set("colorBrandBackgroundInverted", bg);
    t.set("colorBrandBackgroundInvertedHover", mix(bg, accent, 0.1));
    t.set("colorBrandBackgroundInvertedPressed", mix(bg, accent, 0.2));
    t.set("colorBrandBackgroundInvertedSelected", mix(bg, accent, 0.15));
    t.set("colorNeutralCardBackground", p.card);
    t.set("colorNeutralCardBackgroundHover", raise(p.card, 0.05));
    t.set("colorNeutralCardBackgroundPressed", raise(p.card, 0.09));
    t.set("colorNeutralCardBackgroundSelected", raise(p.card, 0.07));
    t.set("colorNeutralCardBackgroundDisabled", p.card);
    t.set("colorNeutralStrokeAccessible", mix(fg, bg, 0.45));
    t.set("colorNeutralStrokeAccessibleHover", mix(fg, bg, 0.35));
    t.set("colorNeutralStrokeAccessiblePressed", mix(fg, bg, 0.3));
    t.set("colorNeutralStrokeAccessibleSelected", accent);
    t.set("colorNeutralStroke1", mix(fg, bg, 0.74));
    t.set("colorNeutralStroke1Hover", mix(fg, bg, 0.66));
    t.set("colorNeutralStroke1Pressed", mix(fg, bg, 0.62));
    t.set("colorNeutralStroke1Selected", mix(fg, bg, 0.66));
    t.set("colorNeutralStroke2", mix(fg, bg, 0.82));
    t.set("colorNeutralStroke3", mix(fg, bg, 0.88));
    t.set("colorNeutralStroke4", mix(fg, bg, 0.92));
    t.set("colorNeutralStroke4Hover", mix(fg, bg, 0.9));
    t.set("colorNeutralStroke4Pressed", mix(fg, bg, 0.88));
    t.set("colorNeutralStroke4Selected", mix(fg, bg, 0.9));
    t.set("colorNeutralStrokeSubtle", mix(fg, bg, 0.82));
    t.set("colorNeutralStrokeOnBrand", bg);
    t.set("colorNeutralStrokeOnBrand2", p.on_brand);
    t.set("colorNeutralStrokeOnBrand2Hover", p.on_brand);
    t.set("colorNeutralStrokeOnBrand2Pressed", p.on_brand);
    t.set("colorNeutralStrokeOnBrand2Selected", p.on_brand);
    t.set("colorBrandStroke1", accent);
    t.set("colorBrandStroke2", mix(accent, bg, 0.5));
    t.set("colorBrandStroke2Hover", mix(accent, bg, 0.4));
    t.set("colorBrandStroke2Pressed", mix(accent, bg, 0.3));
    t.set("colorBrandStroke2Contrast", mix(accent, bg, 0.6));
    t.set("colorCompoundBrandStroke", accent);
    t.set("colorCompoundBrandStrokeHover", p.brand_hover);
    t.set("colorCompoundBrandStrokePressed", p.brand_pressed);
    t.set("colorNeutralStrokeDisabled", mix(fg, bg, 0.85));
    t.set("colorNeutralStrokeDisabled2", mix(fg, bg, 0.9));
    t.set("colorNeutralStrokeInvertedDisabled", alpha(bg, 0.4));
    t.set("colorTransparentStroke", CLEAR);
    t.set("colorTransparentStrokeInteractive", CLEAR);
    t.set("colorTransparentStrokeDisabled", CLEAR);
    t.set("colorNeutralStrokeAlpha", alpha(fg, 0.1));
    t.set("colorNeutralStrokeAlpha2", alpha(fg, 0.2));
    t.set("colorStrokeFocus1", bg);
    t.set("colorStrokeFocus2", accent);
    t.set("colorStatusDangerBackground3Hover", if p.dark { mix(p.red, WHITE, 0.1) } else { mix(p.red, BLACK, 0.1) });
    t.set("colorStatusDangerBackground3Pressed", if p.dark { mix(p.red, WHITE, 0.2) } else { mix(p.red, BLACK, 0.2) });
    t.set("colorDefaultBackground7", p.canvas);
    t.set("backgroundCanvas", p.bg3);
    t.set("themeBackgroundColor", p.bg4);
    t.set("themeColor", fg);
    t.set("themeLoadingScreenColor", p.bg3);
    t.set("themeCarouselTextColor", p.fg3);
    t.set("themeTitleBarBackgroundColor", p.bg5);
    t.set("themeTitleBarColor", p.fg2);
    t.set("themeTitleBarButtonColor", p.fg2);
    t.set("themeTitleBarButtonHoverBackgroundColor", alpha(fg, 0.1));
    t.set("themeTitleBarButtonHoverColor", fg);
    t.set("colorAvatar", p.brand_soft);
    t.set("colorAvatarBackground", mix(accent, bg, 0.6));
    t.set("colorTeamsBrand1Hover", p.brand_hover);
    t.set("colorTeamsBrand1Pressed", p.brand_pressed);
    t.set("colorTeamsBrand1Selected", accent);
    t.set("colorTeamsNeutralStrokeSubtleAlpha", alpha(bg, 0.5));
    t.set("white", bg);
    t.set("black", fg);
    t.set("neutralDark", fg);
    t.set("neutralPrimary", fg);
    t.set("neutralPrimaryAlt", p.fg2);
    t.set("neutralSecondary", p.fg3);
    t.set("neutralSecondaryAlt", p.fg3);
    t.set("neutralTertiary", p.fg4);
    t.set("neutralTertiaryAlt", mix(fg, bg, 0.66));
    t.set("neutralQuaternary", mix(fg, bg, 0.82));
    t.set("neutralQuaternaryAlt", mix(fg, bg, 0.84));
    t.set("neutralLight", mix(fg, bg, 0.8));
    t.set("neutralLighter", raise(bg, 0.06));
    t.set("neutralLighterAlt", raise(bg, 0.03));
    t.set("neutralPrimarySurface", bg);
    t.set("neutralSecondarySurface", p.bg2);
    t.set("neutralTertiarySurface", p.bg3);
    t.set("neutralForeground4", p.fg4);
    t.set("neutralBackground6", raise(bg, 0.1));
    t.set("neutralBackground2Pressed", p.bg2);
    t.set("paneLighterBackground", p.bg2);
    t.set("cardStyleWhite", p.card);
    t.set("suiteuxNeutralLight", mix(fg, bg, 0.7));
    t.set("suiteuxNeutralSecondary", fg);
    t.set("themePrimary", accent);
    t.set("themeDarkAlt", p.brand_hover);
    t.set("themeDark", p.brand_pressed);
    t.set("themeDarker", mix(p.brand_pressed, fg, 0.3));
    t.set("themeSecondary", mix(accent, bg, 0.12));
    t.set("themeTertiary", mix(accent, bg, 0.3));
    t.set("themeLight", mix(accent, bg, 0.62));
    t.set("themeLighter", mix(accent, bg, 0.76));
    t.set("themeLighterAlt", mix(accent, bg, 0.88));
    t.set("themeSecondarySurfaceSelected", mix(accent, bg, 0.76));
    t.set("customBrandBackground3Hover", mix(accent, bg, 0.7));
    t.set("customBrandBackgroundforSelected3", mix(accent, bg, 0.76));
    t.set("customBrandBackground3Pressed", mix(accent, bg, 0.84));
    t.set("customBrandBackgroundforSelected4", mix(accent, bg, 0.7));
    t.set("customBrandBackground4Hover", mix(accent, bg, 0.55));
    t.set("customBrandBackground4Pressed", mix(accent, bg, 0.76));
    t.set("headerBadgeBackground", p.fill);
    t.set("headerBadgeText", p.on_brand);
    t.set("headerBackground", p.bg3);
    t.set("headerBackgroundSearch", p.bg3);
    t.set("headerBrandText", accent);
    t.set("headerTextIcons", p.fg2);
    t.set("headerSearchBoxBackground", raise(p.bg3, 0.08));
    t.set("headerSearchBoxIcon", p.fg3);
    t.set("headerSearchPlaceholderText", p.fg3);
    t.set("headerSearchButtonBackground", p.fill);
    t.set("headerSearchButtonBackgroundHover", p.fill_hover);
    t.set("headerSearchButtonIcon", p.on_brand);
    t.set("headerSearchFilters", accent);
    t.set("headerSearchFiltersHover", p.brand_hover);
    t.set("headerButtonsBackground", p.bg3);
    t.set("headerButtonsBackgroundHover", raise(p.bg3, 0.1));
    t.set("headerButtonsBackgroundSearch", p.bg3);
    t.set("headerButtonsBackgroundSearchHover", raise(p.bg3, 0.1));
    t.set("headerSearchIcon", fg);
    t.set("searchBoxBackground", raise(bg, 0.08));
    t.set("optionalHeaderBadgeHoverText", fg);
    t.set("optionalHeaderBadgeHoverBackground", raise(p.bg3, 0.1));
    t.set("optionalHeaderBadgePressedText", fg);
    t.set("optionalHeaderBadgePressedBackground", raise(p.bg3, 0.16));
    t.set("optionalHeaderBadgeSelectedText", fg);
    t.set("optionalHeaderBadgeSelectedBackground", mix(accent, bg, 0.62));
    t.set("composeNeutralBackground", bg);
    t.set("readingPaneCardBorder", mix(fg, bg, 0.86));
    t.set("readingPaneCardFocusBorder", mix(fg, bg, 0.6));
    t.set("flaggedMessage", mix(p.yellow, bg, 0.86));
    t.set("customYellowBackground", mix(p.yellow, bg, 0.8));
    t.set("messageWebWarning", mix(p.yellow, bg, 0.75));
    t.set("customNeutralNonFocusBackground", raise(bg, 0.12));
    t.set("customNeutralStrokeTransparent2", mix(fg, bg, 0.66));
    t.set("customNeutralStrokeOnBackground1", mix(fg, bg, 0.4));
    t.set("customNeutralStrokeOnBackground1Hover", mix(fg, bg, 0.34));
    t.set("customNeutralStrokeOnBackground1Pressed", mix(fg, bg, 0.38));
    t.set("colorNeutralBackgroundInvertedTransparent4", alpha(fg, 0.05));
    t.set("colorNeutralBackgroundInvertedTransparent5", alpha(fg, 0.05));
    t.set("archiveBigHoverForeground", p.green);
    t.set("archiveBigHoverBackground", mix(p.green, bg, 0.8));
    t.set("deleteBigHoverForeground", p.red);
    t.set("deleteBigHoverBackground", mix(p.red, bg, 0.8));
    t.set("bizBarRed", mix(p.red, bg, 0.8));
    t.set("storageUsageBarBorder", mix(fg, bg, 0.8));
    t.set("calendarWorkHoursBorder", mix(fg, bg, 0.6));
    t.set("copilotChatBackground", bg);
    t.set("appBackgroundGradientColor", alpha(mix(bg, BLACK, 0.4), 0.5));
    t.set("customBlueForeground1", accent);
    t.set("customActiveBlueForegroundHover1", p.brand_hover);
    t.set("communicationBlueWebPrimary", accent);
    t.set("redDark", p.red);
    t.set("yellow", p.yellow);
    t.set("orange", p.orange);
    t.set("red", p.red);
    t.set("blue", p.blue);
    t.set("purple", p.purple);
    t.0
}
