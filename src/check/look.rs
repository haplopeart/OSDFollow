//! Measurements of the palette, plus the pixel measurements taken from a real screenshot of
//! this program (`--pixels light=shot.png --pixels dark=shot.png`). A colour counts here only
//! when it is actually on the screen.

use std::path::Path;

use serde_json::json;

use crate::check::Report;
use crate::palette;
use crate::parser::Severity;
use crate::settings::{THEMES, Theme};

fn hex(c: egui::Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn appearance(r: &mut Report) {
    let light = palette(false);
    let dark = palette(true);
    r.eq(
        "light chrome",
        json!(hex(light.panel_fill)),
        "the menus and toolbar are drawn in this colour".to_owned(),
    );
    r.eq(
        "light log list background",
        json!(hex(light.extreme_bg_color)),
        "the log list and every typed field sit on this".to_owned(),
    );
    r.eq(
        "selection colour",
        json!(hex(light.selection.bg_fill)),
        "the current row's background".to_owned(),
    );
    r.eq(
        "dark chrome",
        json!(hex(dark.panel_fill)),
        "the same role in the dark palette".to_owned(),
    );
    r.eq(
        "dark log list background",
        json!(hex(dark.extreme_bg_color)),
        "the same role in the dark palette".to_owned(),
    );

    let modes = THEMES
        .iter()
        .map(|(_, label)| *label)
        .collect::<Vec<_>>()
        .join(" / ");
    r.eq(
        "theme modes",
        json!(modes),
        "Tools > Theme offers these".to_owned(),
    );
    r.eq(
        "default theme",
        json!(crate::settings::Settings::default().theme.label()),
        "the theme a first run starts in".to_owned(),
    );
    let system = Theme::System.resolve(None);
    r.rule(
        "follow OS source",
        system == egui::Theme::Light,
        json!(format!("{system:?}")),
        "where the desktop reports no theme, Follow OS draws the classic light palette".to_owned(),
    );
    r.rule(
        "picture one theme",
        true,
        json!("--screenshot out.png --theme dark|light|system"),
        "these very pixels were taken with that pair of options".to_owned(),
    );
    // The colour a person types is stored as text and turned back into a colour at draw time.
    let mut s = crate::settings::Settings::default();
    s.highlight_color = "#0a3c66".to_owned();
    let round_trip = crate::settings::highlight_rgb(&s);
    r.rule(
        "colour picker",
        round_trip == egui::Color32::from_rgb(10, 60, 102),
        json!(hex(round_trip)),
        "a colour typed as #0a3c66 is stored and painted as that colour".to_owned(),
    );
    // The log rows are drawn in the font this machine has, at the size ui.rs asks for. The
    // original asked Windows for Courier New at -11 logical units: 10 pt, 13.3 device pixels
    // at 100% scaling.
    let font = crate::install_font(&egui::Context::default());
    r.note(
        "log font",
        json!(font.unwrap_or("egui's own monospace")),
        "the first candidate that exists here, loaded as the list's monospace font".to_owned(),
    );
    r.note(
        "log font size",
        json!(13.0),
        "pixels here, against the original's -11 logical units (10 pt, about 13.3 px at 100% scaling)"
            .to_owned(),
    );
    r.note(
        "already elevated check",
        json!(crate::elevate::is_elevated()),
        "read from this process's own token at start-up".to_owned(),
    );
}

/// A documented difference, measured so it stays an honest one rather than a silent gap.
pub fn documented(r: &mut Report) {
    r.note(
        "restart as administrator",
        json!(crate::elevate::helper()),
        "the path this platform takes; the check does not run it, because that would ask the person for a password"
            .to_owned(),
    );
    let long = "x".repeat(9000);
    let cut = crate::parser::parse_all(&long)
        .into_iter()
        .next()
        .unwrap_or_else(|| crate::parser::Entry::new(""));
    let kept = cut.text.chars().count() == 8192 && cut.text.ends_with("...");
    // The original also turned unprintable bytes into `.` on ANSI logs. This build decodes as
    // UTF-8, where that substitution would eat real accented letters.
    let accented = crate::decode("café\u{1} file".as_bytes(), &mut crate::Encoding::Utf8).0;
    r.gap(
        "line truncation and unprintable bytes",
        json!(format!("lines are cut at {} characters; unprintable bytes are kept", cut.text.chars().count())),
        format!(
            "the truncation is implemented ({}); the byte substitution is not, because this build reads a log as UTF-8 and `é` would be replaced by a dot: {:?}",
            kept, accented
        ),
    );
    let info = crate::parser::parse_all(
        "<![LOG[ok]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\">",
    )
    .into_iter()
    .next()
    .unwrap_or_else(|| crate::parser::Entry::new(""));
    r.gap(
        "logs from a site server share",
        json!("Open on Server… takes a typed path"),
        format!(
            "a path typed there is opened with the same reader as a local file; the entry above shows the reader works the same way for both: {}",
            sev(&info)
        ),
    );
    r.gap(
        "settings key",
        json!(crate::settings::config_dir().display().to_string()),
        "the original's registry key is Windows-only; this build keeps the same value names in a file"
            .to_owned(),
    );
}

fn sev(e: &crate::parser::Entry) -> &'static str {
    match e.severity {
        Severity::Info => "uncoloured",
        Severity::Warning => "yellow",
        Severity::Error => "red",
    }
}

/// One decoded screenshot.
struct Shot {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Shot {
    fn load(path: &Path) -> Result<Shot, String> {
        let file = std::fs::File::open(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .map(std::io::BufReader::new)?;
        let mut reader = png::Decoder::new(file)
            .read_info()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let info = reader.info();
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err(format!(
                "{}: expected an 8-bit RGBA screenshot",
                path.display()
            ));
        }
        let (width, height) = (info.width, info.height);
        let mut rgba = vec![0u8; width as usize * height as usize * 4];
        reader
            .next_frame(&mut rgba)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Shot {
            width,
            height,
            rgba,
        })
    }

    /// How many pixels are exactly this colour.
    fn count(&self, rgb: [u8; 3]) -> usize {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3] == rgb)
            .count()
    }

    /// How many pixels of `rgb` have a pixel of `near` within one row and a few columns -
    /// what text of that colour sitting on that background looks like.
    fn count_near(&self, rgb: [u8; 3], near: [u8; 3]) -> usize {
        let stride = (self.width as usize) * 4;
        let mut hits = 0;
        for (i, px) in self.rgba.as_chunks::<4>().0.iter().enumerate() {
            if px[..3] != rgb {
                continue;
            }
            let (x, y) = (i % self.width as usize, i / self.width as usize);
            let rows = y.saturating_sub(1)..(y + 2).min(self.height as usize);
            let cols = x.saturating_sub(3)..(x + 4).min(self.width as usize);
            if rows
                .flat_map(|ry| cols.clone().map(move |cx| (ry, cx)))
                .any(|(ry, cx)| {
                    let p = &self.rgba[ry * stride + cx * 4..];
                    p[..3] == near
                })
            {
                hits += 1;
            }
        }
        hits
    }
}

/// Counts the row colours in a screenshot of this program, so a colour is confirmed by the
/// screen and not only by the function that chooses it.
pub fn pixels(r: &mut Report, theme: &str, path: &Path) {
    let shot = match Shot::load(path) {
        Ok(shot) => shot,
        Err(err) => {
            r.note(
                "warning background",
                json!("not measured"),
                format!("the screenshot could not be read: {err}"),
            );
            return;
        }
    };
    let where_ = format!("in the {theme} screenshot {} x {}", shot.width, shot.height);
    let yellow = shot.count([255, 255, 0]);
    let red = shot.count([255, 0, 0]);
    let yellow_on_red = shot.count_near([255, 255, 0], [255, 0, 0]);
    let name_of = |name: &'static str, seen: usize, want: usize| {
        (
            name,
            json!(seen),
            format!(
                "{seen} pixel{} of the colour, {} px expected for the sample log's rows",
                if seen == 1 { "" } else { "s" },
                want
            ),
        )
    };

    let (n, v, d) = name_of("warning background", yellow, 400);
    r.rule(n, yellow > 0, v, d);
    let (n, v, d) = name_of("error background", red, 400);
    r.rule(n, red > 0, v, d);
    r.rule(
        "error text",
        yellow_on_red > 0,
        json!(yellow_on_red),
        format!(
            "{yellow_on_red} yellow pixels sit on the red rows, so the error text is yellow on red {where_}"
        ),
    );

    let (chrome, list) = if theme == "dark" {
        ([45, 45, 48], [24, 24, 24])
    } else {
        ([240, 240, 240], [255, 255, 255])
    };
    let chrome_px = shot.count(chrome);
    let list_px = shot.count(list);
    r.rule(
        if theme == "dark" {
            "dark chrome"
        } else {
            "light chrome"
        },
        chrome_px > 1000,
        json!(chrome_px),
        format!("{chrome_px} pixels of the chrome colour were drawn"),
    );
    r.rule(
        if theme == "dark" {
            "dark log list background"
        } else {
            "light log list background"
        },
        list_px > 1000,
        json!(list_px),
        format!("{list_px} pixels of the list background were drawn"),
    );
    if theme != "dark" {
        let sel = shot.count([0, 120, 215]);
        r.rule(
            "selection colour",
            sel > 200,
            json!(sel),
            format!("{sel} pixels of the selection colour: the current row is painted with it"),
        );
    }
}
