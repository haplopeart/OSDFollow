//! The window: menus, toolbar, tabs, the log list, the info pane, the status bar,
//! the shortcuts, the live-follow timer and the screenshot mode.

use std::time::Duration;

use egui::{Align, Key, RichText, ScrollArea, Sense, Ui, ViewportCommand};
use egui_extras::{Column, TableBuilder};

use crate::settings::{self, COLUMNS};
use crate::{ROW_H, TraceApp};

/// A command from a menu, a toolbar button or a shortcut, applied after the UI pass.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Cmd {
    #[default]
    None,
    Open,
    SaveAs,
    CloseTab,
    CopyLine,
    CopyAll,
    Find,
    FindNext,
    FindPrev,
    Highlight,
    Filter,
    ErrorLookup,
    Preferences,
    About,
    /// File > Open on Server: a log on a share on another computer.
    OpenServer,
    /// File > Print (portable: writes the printable page).
    Print,
    /// The elevation button: reopen this program as administrator.
    RestartAdmin,
    Pause,
    Details,
    InfoPane,
    TimeDelta,
    NextTab,
    PrevTab,
    /// Escape inside a dialog.
    CloseDialog,
    /// File ▸ Exit.
    Exit,
}

impl eframe::App for TraceApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut cmd = shortcut(&ctx);
        // A release check, if one is running, answers between frames rather than holding the window
        // open at start-up.
        self.poll_update_check();
        if self.update_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        // The chosen palette, live: Preferences previews its own draft so the person sees the
        // theme while they pick it, and Cancel puts it back on the next frame.
        crate::apply_theme(
            &ctx,
            if self.dialog == crate::Dialog::Preferences {
                self.draft.theme
            } else {
                self.settings.theme
            },
        );

        // The original shows the log it is following in the title bar (observed live on
        // 2026-12-18: "... Trace Log Tool - [C:\path\to\sample.log]"). Ours names itself,
        // because the original's title is Microsoft's, and follows the active tab.
        let title = self.window_title();
        if title != self.shown_title {
            self.shown_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }

        // State the menus need, read out before the UI closures borrow the app.
        let paused = self.docs[self.active].paused;
        let time_delta = self.docs[self.active].time_delta;
        let show_info = self.settings.show_info_pane;
        let show_details = self.settings.show_details;
        let mru = self.settings.mru.clone();
        let theme = self.settings.theme;
        let mut reopen: Option<usize> = None;
        let mut activate: Option<usize> = None;
        let mut theme_pick: Option<crate::settings::Theme> = None;
        // The filter runs once per frame, not once per widget that wants a count: large logs
        // are followed while they are being written, and this pass is over every entry.
        let visible: Vec<usize> = self.visible(self.doc());
        let total = self.doc().entries.len();

        egui::Panel::top("menubar").show(ui, |ui| {
            egui::menu::MenuBar::new().ui(ui, |ui| {
                // The original's bar is exactly File, Tools, Window, Help: .rsrc strings
                // 0x14005d0d6 (&File), 0x14005d1b8 (&Tools), 0x14005d364 (&Window),
                // 0x14005d3dc (&Help). There is no Edit or View menu, and Save As lives on
                // the toolbar only - its one string in the file is the tooltip
                // "Save As (Ctrl+S)" at 0x14005fb80.
                ui.menu_button("File", |ui| {
                    item(ui, &mut cmd, "Open…", "Ctrl+O", Cmd::Open);
                    item(
                        ui,
                        &mut cmd,
                        "Open on Server…",
                        "Ctrl+Shift+O",
                        Cmd::OpenServer,
                    );
                    ui.separator();
                    item(ui, &mut cmd, "Print…", "Ctrl+P", Cmd::Print);
                    item(ui, &mut cmd, "Preferences…", "", Cmd::Preferences);
                    if !mru.is_empty() {
                        // Not in the original: this build remembers the last logs it opened.
                        ui.separator();
                        ui.menu_button("Recent", |ui| {
                            for (i, entry) in mru.iter().enumerate() {
                                if ui.button(short_name(entry)).clicked() {
                                    reopen = Some(i);
                                    ui.close();
                                }
                            }
                        });
                    }
                    ui.separator();
                    if ui.button("Exit  (Alt+F4)").clicked() {
                        cmd = Cmd::Exit;
                        ui.close();
                    }
                });
                ui.menu_button("Tools", |ui| {
                    item(ui, &mut cmd, "Find…", "Ctrl+F", Cmd::Find);
                    item(ui, &mut cmd, "Find Next", "F3", Cmd::FindNext);
                    item(ui, &mut cmd, "Find Previous", "Shift+F3", Cmd::FindPrev);
                    ui.separator();
                    item(ui, &mut cmd, "Copy to Clipboard", "Ctrl+C", Cmd::CopyLine);
                    // The original copies the selected line only; Copy All is this build's.
                    item(
                        ui,
                        &mut cmd,
                        "Copy All to Clipboard",
                        "Ctrl+Shift+C",
                        Cmd::CopyAll,
                    );
                    ui.separator();
                    item(ui, &mut cmd, "Highlight…", "", Cmd::Highlight);
                    item(ui, &mut cmd, "Filter…", "", Cmd::Filter);
                    item(ui, &mut cmd, "Error Lookup…", "Ctrl+L", Cmd::ErrorLookup);
                    ui.separator();
                    // Pause, Hide Details and Hide Info Pane close the original's Tools
                    // menu (0x14005d2f4, 0x14005d314, 0x14005d342).
                    item(
                        ui,
                        &mut cmd,
                        if paused { "Resume" } else { "Pause" },
                        "Ctrl+U",
                        Cmd::Pause,
                    );
                    item(
                        ui,
                        &mut cmd,
                        if show_details {
                            "Hide Details"
                        } else {
                            "Show Details"
                        },
                        "Ctrl+H",
                        Cmd::Details,
                    );
                    item(
                        ui,
                        &mut cmd,
                        if show_info {
                            "Hide Info Pane"
                        } else {
                            "Show Info Pane"
                        },
                        "Ctrl+I",
                        Cmd::InfoPane,
                    );
                    // Not in the original: CMTrace had no theme, it took whatever Windows
                    // gave it (MECHANICS.md 4). The three modes are on request.
                    ui.separator();
                    ui.menu_button("Theme", |ui| {
                        for (mode, label) in settings::THEMES {
                            if ui.selectable_label(theme == mode, label).clicked() {
                                theme_pick = Some(mode);
                                ui.close();
                            }
                        }
                    });
                });
                ui.menu_button("Window", |ui| {
                    item(ui, &mut cmd, "Next Log", "Ctrl+Tab", Cmd::NextTab);
                    item(ui, &mut cmd, "Previous Log", "Ctrl+Shift+Tab", Cmd::PrevTab);
                    item(ui, &mut cmd, "Close Log", "Ctrl+W", Cmd::CloseTab);
                    // The original was a multi-window program (Cascade / Tile Horizontally /
                    // Tile Vertically at 0x14005d378-0x14005d3b8); here the open logs are
                    // tabs in one window, so the menu lists them instead of arranging them.
                    if self.docs.len() > 1 {
                        ui.separator();
                        for (i, doc) in self.docs.iter().enumerate() {
                            if ui.selectable_label(i == self.active, doc.title()).clicked() {
                                activate = Some(i);
                                ui.close();
                            }
                        }
                    }
                });
                ui.menu_button("Help", |ui| {
                    item(ui, &mut cmd, "About", "", Cmd::About);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if paused {
                        ui.label(RichText::new("paused").weak());
                    }
                    if time_delta {
                        ui.label(RichText::new("time delta").weak());
                    }
                    if !show_details {
                        ui.label(RichText::new("details hidden").weak());
                    }
                    if !show_info {
                        ui.label(RichText::new("info hidden").weak());
                    }
                });
            });
        });

        egui::Panel::top("toolbar").show(ui, |ui| {
            // The original's toolbar buttons in its order, with its own tooltip text: the
            // strings at 0x14005fb2a "Open (Ctrl+O)", 0x14005fb4a "Copy to Clipboard
            // (Ctrl+C)", 0x14005fb80 "Save As (Ctrl+S)", 0x14005fbaa "Highlight" / "Find
            // (Ctrl+F)", 0x14005fbdc "Print (Ctrl+P)", 0x14005fbfa "Pause (Ctrl+U)",
            // 0x1400600fa "Open on Server (Ctrl+Shift+O)", 0x14006013a "Time Delta (Ctrl+D)"
            // and 0x140060164 "Toggle Info Pane".
            ui.horizontal(|ui| {
                // The eight buttons the running program actually creates, in its order and
                // its three groups (observed 2026-12-18 at x 97/120/143 | 174/197/220 |
                // 251/274, each 23 x 22). Ours writes the names instead of glyphs.
                tool(ui, &mut cmd, "Open", "Open (Ctrl+O)", Cmd::Open);
                tool(
                    ui,
                    &mut cmd,
                    "Server",
                    "Open on Server (Ctrl+Shift+O)",
                    Cmd::OpenServer,
                );
                tool(ui, &mut cmd, "Print", "Print (Ctrl+P)", Cmd::Print);
                ui.separator();
                tool(
                    ui,
                    &mut cmd,
                    "Copy",
                    "Copy to Clipboard (Ctrl+C)",
                    Cmd::CopyLine,
                );
                tool(ui, &mut cmd, "Find", "Find (Ctrl+F)", Cmd::Find);
                tool(ui, &mut cmd, "Highlight", "Highlight", Cmd::Highlight);
                ui.separator();
                let label = if self.docs[self.active].paused {
                    "Resume"
                } else {
                    "Pause"
                };
                if ui
                    .selectable_label(self.docs[self.active].paused, label)
                    .on_hover_text("Pause (Ctrl+U)")
                    .clicked()
                {
                    cmd = Cmd::Pause;
                }
                if ui
                    .selectable_label(self.settings.show_info_pane, "Info")
                    .on_hover_text("Toggle Info Pane")
                    .clicked()
                {
                    cmd = Cmd::InfoPane;
                }
                // The original binds Ctrl+S and Ctrl+D but puts no button for either on its
                // bar, which is how they were missed here; ours keeps both visible.
                ui.separator();
                tool(ui, &mut cmd, "Save As", "Save As (Ctrl+S)", Cmd::SaveAs);
                if ui
                    .selectable_label(self.docs[self.active].time_delta, "Delta")
                    .on_hover_text("Time Delta (Ctrl+D)")
                    .clicked()
                {
                    cmd = Cmd::TimeDelta;
                }
                if self.settings.filter_text.enabled
                    || self.settings.filter_component.enabled
                    || self.settings.filter_thread.enabled
                    || self.settings.filter_time.enabled
                {
                    ui.separator();
                    let accent = ui.visuals().hyperlink_color;
                    ui.label(RichText::new("filtering").color(accent));
                }
                ui.separator();
                // Not from the original: the person asks for this on locked-down machines.
                let button = egui::Button::new(if self.elevated {
                    "Administrator"
                } else {
                    "Restart as admin"
                });
                if ui
                    .add_enabled(!self.elevated, button)
                    .on_hover_text(if self.elevated {
                        "This window already has administrator rights."
                    } else {
                        "Close this window and open the same logs again as administrator \
                         (UAC will ask first)."
                    })
                    .clicked()
                {
                    cmd = Cmd::RestartAdmin;
                }
            });
        });

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, doc) in self.docs.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    if ui.selectable_label(i == self.active, doc.title()).clicked() {
                        activate = Some(i);
                    }
                }
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                let doc = &self.docs[self.active];
                ui.label(format!(
                    "{} · showing {} of {}",
                    self.status,
                    visible.len(),
                    total
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if doc.paused {
                        let red = ui.visuals().error_fg_color;
                        ui.label(RichText::new("PAUSED").color(red));
                    }
                    // Proves which token we were started with, and why the button reads as it does.
                    ui.label(if self.elevated {
                        "administrator"
                    } else {
                        "standard user"
                    });
                    ui.label(format!("interval {} ms", self.settings.update_interval_ms));
                    // Nothing is downloaded from this: it says a release exists and opens the
                    // release page when asked.
                    if let Some(a) = &self.update_notice
                        && ui.link(format!("{} available", a.version)).clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&a.url));
                    }
                });
            });
        });

        if self.settings.show_info_pane {
            egui::Panel::bottom("info").show(ui, |ui| {
                info_pane(ui, &self.docs[self.active]);
            });
        }

        let mut clicked: Option<Option<usize>> = None;
        let mut props = false;
        egui::CentralPanel::default()
            .frame(
                // COLOR_WINDOW: white in Light, near-black in Dark.
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .inner_margin(0.0),
            )
            .show(ui, |ui| {
                self.log_table(ui, &visible, &mut clicked, &mut props);
            });

        crate::dialogs::show(self, &ctx, &mut cmd);

        if let Some(i) = reopen
            && let Some(path) = self.settings.mru.get(i).cloned()
        {
            self.open(vec![std::path::PathBuf::from(path)], false, false);
        }
        if let Some(i) = activate {
            self.active = i.min(self.docs.len() - 1);
            self.jump = None;
        }
        if let Some(mode) = theme_pick {
            self.settings.theme = mode;
            self.draft.theme = mode;
            self.settings.save();
            self.status = format!("Theme: {}", mode.label());
        }
        if let Some(sel) = clicked {
            self.docs[self.active].selected = sel;
        }
        if props {
            self.dialog = crate::Dialog::EntryProperties;
        }
        if cmd != Cmd::None {
            self.dispatch(cmd);
        }
        self.timer(&ctx);
        self.screenshot(&ctx);
    }
}

impl TraceApp {
    /// The log list: four columns, one colour rule per row, on the white background the
    /// original's list control has (COLOR_WINDOW with COLOR_WINDOWTEXT).
    ///
    /// `visible` is the filtered row set, computed once per frame by the caller.
    fn log_table(
        &self,
        ui: &mut Ui,
        visible: &[usize],
        clicked: &mut Option<Option<usize>>,
        props: &mut bool,
    ) {
        let doc = &self.docs[self.active];
        if doc.empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    "Open a log file (Ctrl+O). Lines that keep growing are followed automatically.",
                );
            });
            return;
        }
        // Measured off the running program on 2026-12-18: in a list 1356 points wide the
        // columns are Log Text 981, Component 134, Date/Time 104, Thread 64, the header is
        // 24 tall and every row 19. Our Courier is drawn larger than the original's, so the
        // three narrow columns keep that order at the width our text needs, and the Log Text
        // column takes the rest - which is what carries the row colours to the right edge,
        // as they go in the original.
        let widths = [0.0, 150.0, 180.0, 115.0];
        // "Hide details" leaves only the log text column, like the original's Ctrl+H.
        let shown = self.settings.shown_columns();
        if shown.is_empty() {
            return;
        }
        let mut table = TableBuilder::new(ui)
            .id_salt("log")
            .striped(false)
            .resizable(true)
            .vscroll(true)
            .stick_to_bottom(true)
            .sense(Sense::click());
        // One column has to absorb the slack; in the original that is the Log Text column,
        // and it is what makes a coloured row reach the right edge of the window.
        let stretch = shown[0];
        for i in &shown {
            let column = if *i == stretch {
                Column::remainder()
            } else {
                Column::initial(widths[*i])
            };
            table = table.column(column.at_least(60.0).resizable(true).clip(true));
        }
        if let Some(row) = self.jump {
            table = table.scroll_to_row(
                row.min(visible.len().saturating_sub(1)),
                Some(Align::Center),
            );
        }
        let selected = doc.selected;
        let settings = &self.settings;
        let previous = previous_timestamp(visible, |i| doc.entries[i].when_ms);
        let table = table.header(24.0, |mut header| {
            for i in &shown {
                header.col(|ui| {
                    ui.strong(COLUMNS[*i]);
                });
            }
        });
        table.body(|body| {
            body.rows(ROW_H, visible.len(), |mut row| {
                let order = row.index();
                let entry = visible[order];
                let e = &doc.entries[entry];
                let is_selected = selected == Some(entry);
                row.set_selected(is_selected);
                let paint = settings.row_colors(e, is_selected);
                let delta = if doc.time_delta {
                    delta_text(e.when_ms, previous(order))
                } else {
                    String::new()
                };
                for i in &shown {
                    let text = match i {
                        // The original draws the Log Text without tabs or line breaks.
                        0 => crate::parser::column_text(&e.text),
                        1 => e.component.clone(),
                        2 => {
                            if doc.time_delta {
                                delta.clone()
                            } else {
                                e.date_time_display()
                            }
                        }
                        _ => e.thread_display(),
                    };
                    row.col(|ui| {
                        if let Some((bg, _)) = paint {
                            ui.painter().rect_filled(ui.max_rect(), 0.0, bg);
                        }
                        let label = RichText::new(text).monospace().size(13.0);
                        // The original paints COLOR_WINDOWTEXT by default and
                        // COLOR_HIGHLIGHTTEXT (white) on the selected row; both follow the theme.
                        let label = match paint {
                            Some((_, fg)) => label.color(fg),
                            None if is_selected => label.color(ui.visuals().selection.stroke.color),
                            None => label.color(ui.visuals().text_color()),
                        };
                        ui.label(label);
                    });
                }
                let response = row.response();
                if response.clicked() {
                    *clicked = Some(Some(entry));
                }
                // Double-click opens the original's Entry Properties dialog.
                if response.double_clicked() {
                    *props = true;
                }
            });
        });
        if !visible.is_empty() && selected.is_some_and(|s| !visible.contains(&s)) {
            *clicked = Some(None);
        }
    }

    /// Re-reads the open files on the original's update interval.
    fn timer(&mut self, ctx: &egui::Context) {
        let interval = Duration::from_millis(self.settings.update_interval_ms.max(500));
        ctx.request_repaint_after(interval.min(Duration::from_millis(250)));
        if self.last_poll.elapsed() >= interval {
            self.last_poll = std::time::Instant::now();
            self.follow();
        }
        if self.last_check.elapsed() >= Duration::from_secs(20) {
            self.last_check = std::time::Instant::now();
            self.settings.save();
        }
    }

    /// Draws a few frames, grabs the pixels, writes the PNG and quits.
    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot_path.clone() else {
            return;
        };
        self.shot_frames += 1;
        if self.shot_frames == 6 {
            let slot = self.shot_slot.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut held) = slot.lock() {
                    *held = Some((*image).clone());
                }
            });
        }
        let image = self.shot_slot.lock().ok().and_then(|mut g| g.take());
        match image {
            Some(image) => {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = save_png(&path, &image);
                self.shot_path = None;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            None => {
                if self.shot_frames > 240 {
                    // The renderer never answered: quit anyway so the process cannot hang.
                    self.shot_path = None;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                ctx.request_repaint();
            }
        }
    }
}

/// Menu row with its shortcut shown on the right, as the original does.
fn item(ui: &mut Ui, cmd: &mut Cmd, label: &str, shortcut: &str, action: Cmd) {
    let text = if shortcut.is_empty() {
        label.to_owned()
    } else {
        format!("{label}  ({shortcut})")
    };
    if ui
        .add(egui::Button::new(text).min_size(egui::vec2(230.0, 0.0)))
        .clicked()
    {
        *cmd = action;
        ui.close();
    }
}

/// A toolbar button with the original's tooltip text.
fn tool(ui: &mut Ui, cmd: &mut Cmd, label: &str, tip: &str, action: Cmd) {
    if ui.button(label).on_hover_text(tip).clicked() {
        *cmd = action;
    }
}

fn short_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

/// The info pane below the list. Read off the running program on 2026-12-18: four label and
/// value pairs in two rows - `Date/Time:` and `Component:` above `Thread:` and `Source:`
/// (statics 1041-1045, label columns at x 91 and 304, rows 19 pixels apart) - and the entry's
/// text in its own box underneath (the read-only edit 1046).
fn info_pane(ui: &mut Ui, doc: &crate::Doc) {
    let Some(entry) = doc.selected.and_then(|i| doc.entries.get(i)) else {
        ui.label("Select a row to see its details.");
        return;
    };
    ui.horizontal(|ui| {
        field(ui, "Date/Time:", &entry.date_time_display());
        field(ui, "Component:", &entry.component);
    });
    ui.horizontal(|ui| {
        field(ui, "Thread:", &entry.thread_display());
        field(ui, "Source:", &entry.source);
    });
    // The text box gets its own scroll area, so a long or joined entry stays readable without
    // pushing the four fields out of sight.
    ui.separator();
    ScrollArea::vertical()
        .max_height(64.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(RichText::new(&entry.text).monospace());
        });
}

/// One "Label: value" pair of the info pane, given a fixed width so the second pair in the
/// row starts in the same place every time, as the original's statics do.
fn field(ui: &mut Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).strong());
    ui.add_sized([210.0, 0.0], egui::Label::new(value).truncate());
}

/// Time since the previous entry that has a timestamp.
fn previous_timestamp(
    visible: &[usize],
    mut when: impl FnMut(usize) -> Option<i64>,
) -> impl Fn(usize) -> Option<i64> {
    let mut last: Vec<Option<i64>> = Vec::with_capacity(visible.len());
    let mut running = None;
    for i in visible {
        running = when(*i).or(running);
        last.push(running);
    }
    move |order| {
        if order == 0 { None } else { last[order - 1] }
    }
}

fn delta_text(when: Option<i64>, previous: Option<i64>) -> String {
    match (when, previous) {
        (Some(a), Some(b)) => {
            let d = a - b;
            format!("+{}.{:03}", d / 1000, (d % 1000).abs())
        }
        _ => String::new(),
    }
}

/// Reads the keyboard, translating the original's accelerators.
fn shortcut(ctx: &egui::Context) -> Cmd {
    let typing = ctx.memory(|m| m.focused().is_some());
    ctx.input(|i| {
        let ctrl = i.modifiers.command;
        let shift = i.modifiers.shift;
        if i.key_pressed(Key::Escape) {
            return Cmd::CloseDialog;
        }
        if ctrl && shift && i.key_pressed(Key::O) {
            return Cmd::OpenServer;
        }
        if ctrl && i.key_pressed(Key::O) {
            return Cmd::Open;
        }
        if ctrl && i.key_pressed(Key::S) {
            return Cmd::SaveAs;
        }
        if ctrl && i.key_pressed(Key::P) {
            return Cmd::Print;
        }
        if i.key_pressed(Key::F1) {
            return Cmd::About;
        }
        if ctrl && i.key_pressed(Key::W) {
            return Cmd::CloseTab;
        }
        if ctrl && i.key_pressed(Key::F) {
            return Cmd::Find;
        }
        if i.key_pressed(Key::F3) {
            return if shift { Cmd::FindPrev } else { Cmd::FindNext };
        }
        if ctrl && i.key_pressed(Key::L) {
            return Cmd::ErrorLookup;
        }
        if ctrl && i.key_pressed(Key::U) {
            return Cmd::Pause;
        }
        if ctrl && i.key_pressed(Key::H) {
            return Cmd::Details;
        }
        if ctrl && i.key_pressed(Key::I) {
            return Cmd::InfoPane;
        }
        if ctrl && i.key_pressed(Key::D) {
            return Cmd::TimeDelta;
        }
        if ctrl && !typing && i.key_pressed(Key::C) {
            return if shift { Cmd::CopyAll } else { Cmd::CopyLine };
        }
        if ctrl && i.key_pressed(Key::Tab) {
            return if shift { Cmd::PrevTab } else { Cmd::NextTab };
        }
        Cmd::None
    })
}

/// Writes the captured window as a PNG.
fn save_png(path: &std::path::Path, image: &egui::ColorImage) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(file, image.width() as u32, image.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let rgba: Vec<u8> = image
        .pixels()
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    encoder
        .write_header()?
        .write_image_data(&rgba)
        .map_err(|e| std::io::Error::other(e.to_string()))
}
