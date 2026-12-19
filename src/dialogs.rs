//! The dialogs: Highlight, Filter Settings, Find, Preferences, Error Lookup, About,
//! Merge, Open on Server and Entry Properties, plus the command dispatch and the pickers.
//!
//! The wording of each page follows the strings in the original's resources (MECHANICS.md
//! section 12); the program's own name is used everywhere it shows an identity.

use std::path::PathBuf;

use egui::{Align2, Color32, RichText, Ui, ViewportCommand};

use crate::settings::{CLAUSES, Clause, Settings, TEXT_CLAUSES, THREAD_CLAUSES, TIME_CLAUSES};
use crate::ui::Cmd;
use crate::{Dialog, TraceApp};

/// Draws whichever dialog is open. Escape closes it (see `Cmd::CloseDialog`).
pub fn show(app: &mut TraceApp, ctx: &egui::Context, cmd: &mut Cmd) {
    match app.dialog {
        Dialog::None => {}
        // 0x14005d9ce "Highlight", 0x14005da32 the instruction, 0x14005db0e "Case sensitive",
        // 0x14005dbfe "<< Add", 0x14005dc26 "Remove >>", 0x14005dc56 "Move Up", 0x14005dc82
        // "Move Down". The colour is not here - it lives on the Preferences General page.
        Dialog::Highlight => {
            let mut ok = false;
            let mut cancel = false;
            window(ctx, "Highlight", |ui| {
                ui.label(
                    "Enter the string to search for. All lines containing the text \
                     will be highlighted.",
                );
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.word_edit).desired_width(220.0));
                    if ui.button("<< Add").clicked() && !app.word_edit.trim().is_empty() {
                        let word = app.word_edit.trim().to_owned();
                        if !app.draft.highlight_text.contains(&word) {
                            app.draft.highlight_text.push(word);
                        }
                        app.word_edit.clear();
                    }
                });
                ui.checkbox(&mut app.draft.highlight_case_sensitive, "Case sensitive");
                word_list(ui, &mut app.draft, &mut app.word_selected);
                ui.separator();
                bottom_buttons(ui, &mut ok, &mut cancel);
            });
            if ok {
                app.settings.highlight_text = app.draft.highlight_text.clone();
                app.settings.highlight_case_sensitive = app.draft.highlight_case_sensitive;
                app.refresh_all_highlights();
                app.settings.save();
                app.dialog = Dialog::None;
            } else if cancel {
                app.dialog = Dialog::None;
            }
        }
        // 0x14005dfd6 "Filter Settings", 0x14005e046 the instruction, and the four rows
        // 0x14005e14e / 0x14005e1d6 / 0x14005e25e / 0x14005e2de.
        Dialog::Filter => {
            let mut ok = false;
            let mut cancel = false;
            window(ctx, "Filter Settings", |ui| {
                ui.label(
                    "Select the filtering options for this window. Log statements that do \
                     not meet all of the criteria will not be displayed.",
                );
                ui.add_space(6.0);
                filter_row(
                    ui,
                    "Filter when the Entry Text",
                    &mut app.draft.filter_text,
                    &TEXT_CLAUSES,
                );
                filter_row(
                    ui,
                    "Filter when the Component",
                    &mut app.draft.filter_component,
                    &TEXT_CLAUSES,
                );
                filter_row(
                    ui,
                    "Filter when the Thread",
                    &mut app.draft.filter_thread,
                    &THREAD_CLAUSES,
                );
                filter_row(
                    ui,
                    "Filter when the Time",
                    &mut app.draft.filter_time,
                    &TIME_CLAUSES,
                );
                ui.label(
                    RichText::new(
                        "Time accepts HH:MM:SS or MM-DD-YYYY HH:MM:SS. Every comparison is \
                         case-insensitive, like the original.",
                    )
                    .weak(),
                );
                ui.separator();
                bottom_buttons(ui, &mut ok, &mut cancel);
            });
            if ok {
                app.settings.filter_text = app.draft.filter_text.clone();
                app.settings.filter_component = app.draft.filter_component.clone();
                app.settings.filter_thread = app.draft.filter_thread.clone();
                app.settings.filter_time = app.draft.filter_time.clone();
                app.settings.save();
                app.dialog = Dialog::None;
            } else if cancel {
                app.dialog = Dialog::None;
            }
        }
        // 0x14005ede6 "Find", 0x14005ee2c "Find what:", 0x14005ee84 "Match case",
        // 0x14005eebc "Direction", 0x14005eef0 "Up", 0x14005ef18 "Down", 0x14005ef44 "Find".
        Dialog::Find => {
            let mut close = false;
            let mut again = false;
            window(ctx, "Find", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Find what:");
                    ui.add(egui::TextEdit::singleline(&mut app.find_what).desired_width(240.0));
                });
                ui.checkbox(&mut app.find_match_case, "Match case");
                ui.label("Direction");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut app.find_up, true, "Up");
                    ui.radio_value(&mut app.find_up, false, "Down");
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Find  (F3)").clicked() {
                        again = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if again {
                let forward = !app.find_up;
                app.find(forward);
            }
            if close {
                app.dialog = Dialog::None;
            }
        }
        // The original's Preferences has three pages: General (0x14005e74e), Printing
        // (0x14005ea36) and Advanced (0x14005ebf6).
        Dialog::Preferences => {
            let mut ok = false;
            let mut cancel = false;
            window(ctx, "Preferences", |ui| {
                ui.horizontal(|ui| {
                    for (i, name) in ["General", "Printing", "Advanced"].iter().enumerate() {
                        if ui.selectable_label(app.prefs_tab == i, *name).clicked() {
                            app.prefs_tab = i;
                        }
                    }
                });
                ui.separator();
                match app.prefs_tab {
                    0 => preferences_general(ui, &mut app.draft, &mut app.color_edit),
                    1 => preferences_printing(ui, &mut app.draft),
                    _ => preferences_advanced(ui, &mut app.draft),
                }
                ui.separator();
                bottom_buttons(ui, &mut ok, &mut cancel);
            });
            if ok {
                let mut next = app.draft.clone();
                // "The update interval cannot be less than 500 milliseconds." (0x14005fc20)
                if next.update_interval_ms < 500 {
                    next.update_interval_ms = 500;
                    app.error = Some(
                        "The update interval cannot be less than 500 milliseconds.".to_owned(),
                    );
                }
                let switched_on = next.check_for_updates && !app.settings.check_for_updates;
                if switched_on {
                    // Asking now, rather than whenever the person next happens to restart.
                    next.update_last_check = 0;
                }
                app.settings = next;
                app.settings.save();
                if switched_on {
                    app.update_rx = crate::start_update_check(&app.settings);
                }
                app.refresh_all_highlights();
                app.dialog = Dialog::None;
            } else if cancel {
                app.dialog = Dialog::None;
            }
        }
        // 0x14005f196 "Error Lookup", 0x14005f1ec "Error code:", 0x14005f244 "Lookup",
        // 0x14005f290 "Close", 0x14005ff22 "Error not found".
        Dialog::ErrorLookup => {
            window(ctx, "Error Lookup", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Error code:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.err_lookup_code).desired_width(140.0),
                    );
                    if ui.button("Lookup").clicked() {
                        app.err_lookup_result = lookup_error(&app.err_lookup_code);
                    }
                });
                match &app.err_lookup_result {
                    Some(text) => {
                        ui.label(RichText::new(text).monospace());
                        if ui.button("Copy").clicked() {
                            app.ctx.copy_text(text.clone());
                        }
                    }
                    None => {
                        ui.label(
                            "Enter a decimal or 0x hex code. Deployment logs print Win32, WMI \
                             and WinHTTP codes. Windows is asked for its own message, as the \
                             original did; where it is silent a short built-in list answers, and \
                             anything neither holds reports \u{22}Error not found\u{22}.",
                        );
                    }
                }
                ui.separator();
                if ui.button("Close").clicked() {
                    app.dialog = Dialog::None;
                }
            });
        }
        // The merge dialog: 0x14005e514 "Merge selected files" and 0x14005e49c "Ignore
        // existing lines".
        Dialog::Merge => {
            let mut ok = false;
            let mut cancel = false;
            let names: Vec<String> = app
                .pending
                .iter()
                .map(|p| short_name(&p.display().to_string()))
                .collect();
            window(ctx, "Merge", |ui| {
                ui.label(format!("{} files selected:", names.len()));
                egui::ScrollArea::vertical()
                    .max_height(120.0)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        for name in &names {
                            ui.label(name);
                        }
                    });
                ui.checkbox(&mut app.merge_selected, "Merge selected files");
                ui.label(RichText::new("Unticked opens each file in its own tab.").weak());
                ui.checkbox(
                    &mut app.draft.ignore_existing_lines,
                    "Ignore existing lines",
                );
                ui.label(
                    RichText::new("Tick to leave out a file this window is already following.")
                        .weak(),
                );
                ui.separator();
                bottom_buttons(ui, &mut ok, &mut cancel);
            });
            if ok {
                let merge = app.merge_selected;
                let ignore = app.draft.ignore_existing_lines;
                let paths = std::mem::take(&mut app.pending);
                app.settings.ignore_existing_lines = ignore;
                app.settings.save();
                app.dialog = Dialog::None;
                if merge {
                    app.open(paths, true, ignore);
                } else {
                    for path in paths {
                        app.open(vec![path], false, false);
                    }
                }
            } else if cancel {
                app.pending.clear();
                app.dialog = Dialog::None;
            }
        }
        // File > Open on Server (0x14005d104). The original asked for a Configuration
        // Manager site server; this build takes any share path it can read.
        Dialog::OpenServer => {
            let mut ok = false;
            let mut cancel = false;
            window(ctx, "Open on Server", |ui| {
                ui.label("Open a log from another computer.");
                ui.add(egui::TextEdit::singleline(&mut app.server_path).desired_width(380.0));
                ui.label(
                    RichText::new(
                        "Windows: \\\\server\\share\\path\\file.log   Linux, macOS: \
                         /Volumes or a mounted path.",
                    )
                    .weak(),
                );
                ui.separator();
                bottom_buttons(ui, &mut ok, &mut cancel);
            });
            if ok {
                let path = app.server_path.trim().to_owned();
                app.dialog = Dialog::None;
                if !path.is_empty() {
                    // A `\\server\share` path is SMB, and only Windows opens that by itself. Off
                    // Windows the operating system's own answer is "no such file or directory",
                    // which sends a person checking their spelling instead of mounting the share,
                    // so say which of the two it is.
                    if !cfg!(windows) && path.starts_with("\\\\") {
                        app.error = Some(format!(
                            "{path} is a Windows share path, which only Windows opens by itself. \
                             Mount the share and open the file from where it is mounted."
                        ));
                    } else {
                        app.open(vec![PathBuf::from(path)], false, false);
                    }
                }
            } else if cancel {
                app.dialog = Dialog::None;
            }
        }
        // Double-click a row: 0x14005e59e "Entry Properties" with Component / Thread /
        // Date / Time (0x14005e616, 0x14005e662, 0x14005e6aa, 0x14005e6ee).
        Dialog::EntryProperties => {
            window(ctx, "Entry Properties", |ui| {
                let doc = &app.docs[app.active];
                match doc.selected.and_then(|i| doc.entries.get(i)) {
                    None => {
                        ui.label("Select a row first.");
                    }
                    Some(entry) => {
                        let (date, clock) = entry.date_parts();
                        egui::Grid::new("entry")
                            .num_columns(2)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                ui.label("Component:");
                                ui.label(entry.component.clone());
                                ui.end_row();
                                ui.label("Thread:");
                                ui.label(entry.thread_display());
                                ui.end_row();
                                ui.label("Date:");
                                ui.label(date);
                                ui.end_row();
                                ui.label("Time:");
                                ui.label(clock);
                                ui.end_row();
                                ui.label("Source:");
                                ui.label(entry.source.clone());
                                ui.end_row();
                            });
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(160.0)
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                ui.label(RichText::new(entry.text.clone()).monospace());
                            });
                    }
                }
                ui.separator();
                if ui.button("Close").clicked() {
                    app.dialog = Dialog::None;
                }
            });
        }
        Dialog::About => {
            window(ctx, "About", |ui| {
                ui.label(RichText::new("OSDFollow").strong().heading());
                ui.label(format!(
                    "Version {} — \"{}\" edition",
                    env!("CARGO_PKG_VERSION"),
                    crate::EDITION
                ));
                // Which build this is, for the day a report needs it: same version, different
                // commit or different platform is a different answer.
                ui.label(
                    RichText::new(format!(
                        "built {} for {}",
                        env!("OSDFOLLOW_SHA"),
                        env!("OSDFOLLOW_TARGET")
                    ))
                    .weak(),
                );
                if let Some(a) = &app.update_notice {
                    ui.horizontal(|ui| {
                        ui.label(format!("Version {} is available.", a.version));
                        if ui.link("Release page").clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(&a.url));
                        }
                    });
                }
                ui.label(
                    "A free, open-source viewer for <![LOG[ … ]LOG]!> and legacy $$ trace \
                     logs, rebuilt from the behaviour of the original trace log tool.",
                );
                ui.label(
                    "Live following, red and yellow rows, highlight words, filtering, find, \
                     the info pane, merging and restarting as administrator, on Windows, \
                     Linux and macOS.",
                );
                ui.label(
                    RichText::new(
                        "Not affiliated with any vendor; no product names or \
                                   marks are used.",
                    )
                    .weak(),
                );
                ui.separator();
                ui.hyperlink_to(
                    "github.com/haplopeart/OSDFollow",
                    "https://github.com/haplopeart/OSDFollow",
                );
                ui.label(RichText::new("Source, issues and releases.").weak());
                ui.add_space(6.0);
                ui.label("If this saves you time on a call:");
                ui.horizontal(|ui| {
                    ui.hyperlink_to("Patreon", "https://patreon.com/haplopeart");
                    ui.separator();
                    ui.hyperlink_to("Buy Me a Coffee", "https://buymeacoffee.com/haplopeart");
                });
                ui.separator();
                if ui.button("Close").clicked() {
                    app.dialog = Dialog::None;
                }
            });
        }
    }

    if let Some(message) = app.error.clone() {
        let mut close = false;
        window(ctx, "Problem", |ui| {
            ui.label(RichText::new(message).monospace());
            if ui.button("OK").clicked() {
                close = true;
            }
        });
        if close {
            app.error = None;
        }
    }
    let _ = cmd;
}

/// A centred, non-collapsible window, like the original's modal dialogs.
fn window(ctx: &egui::Context, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Window::new(title)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, body);
}

impl TraceApp {
    /// Runs a command picked from a menu, the toolbar or the keyboard.
    pub fn dispatch(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::None => {}
            // One dialog takes several files at once, like the original: more than one
            // selection asks the merge question.
            Cmd::Open => {
                if let Some(paths) = pick_files(&self.settings.last_directory) {
                    self.open_picked(paths);
                }
            }
            Cmd::OpenServer => {
                self.server_path.clear();
                self.dialog = Dialog::OpenServer;
            }
            Cmd::SaveAs => {
                if let Some(path) = pick_save(&self.settings.last_directory, "log") {
                    match self.save_as(&path) {
                        Ok(()) => {
                            self.status = format!("Saved {}", path.display());
                            self.settings.last_directory = dir_of(&path);
                        }
                        Err(err) => self.error = Some(format!("{}", err)),
                    }
                }
            }
            // The original sent the log to a printer (Ctrl+P); a printable page in a file
            // is the portable form of the same command.
            Cmd::Print => {
                if let Some(path) = pick_save(&self.settings.last_directory, "html") {
                    match self.export_html(&path) {
                        Ok(()) => {
                            self.status = format!("Printable page written to {}", path.display());
                            self.settings.last_directory = dir_of(&path);
                        }
                        Err(err) => self.error = Some(format!("{}", err)),
                    }
                }
            }
            Cmd::CloseTab => self.close_tab(),
            Cmd::Exit => {
                self.settings.save();
                self.ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Cmd::CopyLine => self.copy_selection(),
            Cmd::CopyAll => self.copy_all(),
            Cmd::Find => self.dialog = Dialog::Find,
            Cmd::FindNext => self.find(true),
            Cmd::FindPrev => self.find(false),
            Cmd::Highlight => {
                self.draft = self.settings.clone();
                self.color_edit = self.settings.highlight_color.clone();
                self.word_selected = None;
                self.dialog = Dialog::Highlight;
            }
            Cmd::Filter => {
                self.draft = self.settings.clone();
                self.dialog = Dialog::Filter;
            }
            Cmd::Preferences => {
                self.draft = self.settings.clone();
                self.color_edit = self.settings.highlight_color.clone();
                self.prefs_tab = 0;
                self.dialog = Dialog::Preferences;
            }
            Cmd::ErrorLookup => {
                self.err_lookup_result = None;
                self.dialog = Dialog::ErrorLookup;
            }
            Cmd::About => self.dialog = Dialog::About,
            Cmd::RestartAdmin => self.restart_as_admin(),
            Cmd::Pause => {
                let paused = &mut self.docs[self.active].paused;
                *paused = !*paused;
                self.status = if *paused {
                    "Following paused (Ctrl+U)".to_owned()
                } else {
                    "Following the end of the file".to_owned()
                };
            }
            Cmd::Details => {
                self.settings.show_details = !self.settings.show_details;
                self.status = if self.settings.show_details {
                    "All columns shown".to_owned()
                } else {
                    "Only the log text column is shown".to_owned()
                };
            }
            Cmd::InfoPane => {
                self.settings.show_info_pane = !self.settings.show_info_pane;
            }
            Cmd::TimeDelta => {
                let delta = &mut self.docs[self.active].time_delta;
                *delta = !*delta;
                self.status = if *delta {
                    "The Date/Time column shows the gap since the previous entry".to_owned()
                } else {
                    "The Date/Time column shows the entry time".to_owned()
                };
            }
            Cmd::NextTab => {
                self.active = (self.active + 1) % self.docs.len();
                self.jump = None;
            }
            Cmd::PrevTab => {
                let n = self.docs.len();
                self.active = (self.active + n - 1) % n;
                self.jump = None;
            }
            Cmd::CloseDialog => {
                if self.dialog != Dialog::None {
                    self.dialog = Dialog::None;
                    self.pending.clear();
                } else {
                    self.error = None;
                }
            }
        }
    }

    /// Re-runs the highlight rules over everything already read.
    pub fn refresh_all_highlights(&mut self) {
        for doc in self.docs.iter_mut() {
            for entry in doc.entries.iter_mut() {
                entry.highlighted = self.settings.matches_highlight(entry);
            }
        }
    }
}

/// The words in the Highlight dialog, with the original's Remove / Move Up / Move Down.
fn word_list(ui: &mut Ui, draft: &mut Settings, selected: &mut Option<usize>) {
    egui::ScrollArea::vertical()
        .max_height(140.0)
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            for (i, word) in draft.highlight_text.iter().enumerate() {
                if ui
                    .selectable_label(*selected == Some(i), word.as_str())
                    .clicked()
                {
                    *selected = Some(i);
                }
            }
        });
    ui.horizontal(|ui| {
        if ui.button("Remove >>").clicked()
            && let Some(i) = *selected
        {
            if i < draft.highlight_text.len() {
                draft.highlight_text.remove(i);
            }
            *selected = None;
        }
        if ui.button("Move Up").clicked()
            && let Some(i) = *selected
            && i > 0
        {
            draft.highlight_text.swap(i - 1, i);
            *selected = Some(i - 1);
        }
        if ui.button("Move Down").clicked()
            && let Some(i) = *selected
            && i + 1 < draft.highlight_text.len()
        {
            draft.highlight_text.swap(i + 1, i);
            *selected = Some(i + 1);
        }
    });
}

fn filter_row(ui: &mut Ui, label: &str, row: &mut crate::settings::FilterRow, clauses: &[Clause]) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut row.enabled, label);
        egui::ComboBox::from_id_salt(label)
            .selected_text(row.clause.label())
            .show_ui(ui, |ui| {
                // Each row offers only the clauses the original compares on it.
                for clause in clauses {
                    let text = CLAUSES[*clause as usize];
                    let _ = ui.selectable_value(&mut row.clause, *clause, text);
                }
            });
        ui.add(egui::TextEdit::singleline(&mut row.value).desired_width(190.0));
    });
}

/// Preferences > General: "Select viewing options", the Update Interval, Highlight colour
/// and Columns groups (0x14005e7ae, 0x14005e812, 0x14005e906, 0x14005e9ee).
fn preferences_general(ui: &mut Ui, draft: &mut Settings, color_edit: &mut String) {
    ui.label("Select viewing options");
    // Not in the original: it had no theme, so this page has one of this build's own.
    // The window changes as the buttons are pressed; Cancel puts it back.
    ui.group(|ui| {
        ui.label("Appearance");
        ui.horizontal(|ui| {
            ui.label("Theme");
            for (mode, label) in crate::settings::THEMES {
                ui.radio_value(&mut draft.theme, mode, label);
            }
        });
    });
    ui.group(|ui| {
        ui.label("Update Interval");
        ui.horizontal(|ui| {
            ui.label("Check for new lines every");
            ui.add(
                egui::DragValue::new(&mut draft.update_interval_ms)
                    .range(500..=60_000)
                    .speed(50),
            );
            ui.label("milliseconds");
        });
    });
    ui.group(|ui| {
        ui.label("New versions");
        ui.checkbox(
            &mut draft.check_for_updates,
            "Ask about once a day whether a newer version exists",
        );
        ui.label(
            RichText::new(
                "One request for the name of the newest release. No install identifier, no log \
                 content, no paths and no name. Off until you turn it on.",
            )
            .weak(),
        );
    });
    ui.group(|ui| {
        ui.label("Highlight");
        ui.label("Use this color for highlighting log entries");
        colour_row(ui, draft, color_edit);
    });
    ui.group(|ui| {
        ui.label("Columns");
        ui.horizontal(|ui| {
            for (i, name) in crate::settings::COLUMNS.iter().enumerate() {
                let mut on = draft.column_state[i];
                if ui.checkbox(&mut on, *name).changed() {
                    draft.column_state[i] = on;
                }
            }
        });
    });
}

/// Preferences > Printing: "Select printing options", which columns go on the page
/// (the PrintColumn value, 0x140035f40) and the orientation (0x14005eb5e).
fn preferences_printing(ui: &mut Ui, draft: &mut Settings) {
    ui.label("Select printing options");
    ui.group(|ui| {
        ui.label("Columns");
        ui.horizontal(|ui| {
            ui.label("Print the first");
            egui::ComboBox::from_id_salt("print_columns")
                .selected_text(format!("{}", print_columns(draft)))
                .show_ui(ui, |ui| {
                    for n in 1..=crate::settings::COLUMNS.len() {
                        let _ = ui.selectable_value(&mut draft.print_column, n, n.to_string());
                    }
                });
            ui.label("of the four columns");
        });
    });
    ui.group(|ui| {
        ui.label("Orientation");
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut draft.print_orientation,
                "portrait".to_owned(),
                "Portrait",
            );
            ui.radio_value(
                &mut draft.print_orientation,
                "landscape".to_owned(),
                "Landscape",
            );
        });
    });
}

/// How many of the four columns a page carries. The original stores one number; 0 means
/// everything, which is what a log reader wants by default.
pub fn print_columns(draft: &Settings) -> usize {
    if draft.print_column == 0 || draft.print_column > crate::settings::COLUMNS.len() {
        crate::settings::COLUMNS.len()
    } else {
        draft.print_column
    }
}

/// Preferences > Advanced: "Advanced configuration options" and the Refresh Interval
/// group (0x14005ec68, 0x14005ece0, 0x14005ed24, 0x14005edac).
fn preferences_advanced(ui: &mut Ui, draft: &mut Settings) {
    ui.label("Advanced configuration options");
    ui.group(|ui| {
        ui.label("Refresh Interval");
        ui.horizontal(|ui| {
            ui.label("Force display to refresh after every");
            ui.add(egui::DragValue::new(&mut draft.refresh_interval_lines).range(0..=100_000));
            ui.label("lines loaded");
        });
        ui.label(
            RichText::new(
                "The original repaints the list every N new lines; this window is redrawn \
                 continuously, so the number is only remembered.",
            )
            .weak(),
        );
    });
}

/// The colour box. The original's "Select..." button (0x14005e9a6) opened the Windows
/// colour dialog; typing the value and picking a preset works on every system.
fn colour_row(ui: &mut Ui, draft: &mut Settings, color_edit: &mut String) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(color_edit).desired_width(70.0));
        match settings_color(color_edit) {
            Some(rgb) => {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(46.0, 16.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, rgb);
                if ui.button("Use").clicked() {
                    draft.highlight_color = color_edit.clone();
                }
            }
            None => {
                ui.label(RichText::new("RRGGBB").color(Color32::RED));
            }
        }
    });
    ui.horizontal(|ui| {
        for hex in ["FFFF00", "FFA500", "00FF00", "00BFFF", "FF7F50"] {
            if ui.button(hex).clicked() {
                *color_edit = hex.to_owned();
                draft.highlight_color = hex.to_owned();
            }
        }
    });
}

fn bottom_buttons(ui: &mut Ui, ok: &mut bool, cancel: &mut bool) {
    ui.horizontal(|ui| {
        if ui.button("OK").clicked() {
            *ok = true;
        }
        if ui.button("Cancel").clicked() {
            *cancel = true;
        }
    });
}

fn settings_color(hex: &str) -> Option<Color32> {
    crate::settings::normalize_hex(hex).map(|hex| {
        let v = u32::from_str_radix(&hex, 16).unwrap_or(0xFF_FFFF);
        Color32::from_rgb(
            ((v >> 16) & 0xFF) as u8,
            ((v >> 8) & 0xFF) as u8,
            (v & 0xFF) as u8,
        )
    })
}

fn dir_of(path: &std::path::Path) -> String {
    path.parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

fn short_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

/// The original offers "Log Files (*.log)", "Old Log Files (*.lo_)" and "All Files"
/// (0x14005f6f8), and several files at once are allowed - that is how a merge starts.
pub const OPEN_FILTERS: [(&str, &[&str]); 3] = [
    ("Log Files", &["log"]),
    ("Old Log Files", &["lo_"]),
    ("All Files", &["*"]),
];

fn pick_files(last: &str) -> Option<Vec<PathBuf>> {
    let mut dialog = rfd::FileDialog::new();
    for (name, extensions) in OPEN_FILTERS {
        dialog = dialog.add_filter(name, extensions);
    }
    if !last.is_empty() {
        dialog = dialog.set_directory(last);
    }
    dialog.pick_files()
}

fn pick_save(last: &str, extension: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .add_filter(extension.to_uppercase().as_str(), &[extension])
        .add_filter("All Files", &["*"]);
    if !last.is_empty() {
        dialog = dialog.set_directory(last);
    }
    dialog.save_file()
}

/// What the system itself says about a code, which is what the original asked. Every message
/// resource on the machine can answer, not just the handful of codes in the list below.
#[cfg(windows)]
fn system_message(code: u32) -> Option<String> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::System::Diagnostics::Debug::{
        FORMAT_MESSAGE_ALLOCATE_BUFFER, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
        FormatMessageW,
    };
    use windows::core::PWSTR;

    // ASK_ALLOCATE hands back its own buffer, so no size guess is needed; IGNORE_INSERTS stops a
    // message holding `%1` from being printed with nothing substituted for it. The address of the
    // pointer is what the call writes, which is why this is not simply a PWSTR.
    let mut holder: *mut u16 = core::ptr::null_mut();
    let written = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_ALLOCATE_BUFFER
                | FORMAT_MESSAGE_FROM_SYSTEM
                | FORMAT_MESSAGE_IGNORE_INSERTS,
            None,
            code,
            0,
            PWSTR(&mut holder as *mut *mut u16 as *mut u16),
            0,
            None,
        )
    };
    if written == 0 || holder.is_null() {
        return None;
    }
    let text = unsafe { PWSTR(holder).to_string() };
    unsafe { LocalFree(Some(HLOCAL(holder as *mut core::ffi::c_void))) };
    // Windows ends most messages with `.\r\n`; a row of the dialog shows one line.
    let text = text
        .ok()?
        .trim_end_matches(['\r', '\n', ' '])
        .trim_end_matches('.')
        .to_owned();
    (!text.is_empty()).then_some(text)
}

/// Off Windows there is no message table to ask, so the list in `lookup_error` is all there is.
#[cfg(not(windows))]
fn system_message(_code: u32) -> Option<String> {
    None
}

/// The error text, from the system where there is one and from this list elsewhere. The list holds
/// the codes deployment logs actually print, including the WMI ones, whose messages do not sit in a
/// table `FormatMessageW` can reach.
/// The number the Error Lookup box means: `0x` means hex, anything else is decimal, which is what the
/// box's own label promises. The result line always prints the code in hex, so the reading that was
/// applied is visible in the answer rather than something the person has to guess.
fn parse_code(raw: &str) -> Option<u32> {
    let raw = raw.trim();
    let digits = raw.trim_start_matches("0x").trim_start_matches("0X");
    if raw.len() > digits.len() {
        u32::from_str_radix(digits, 16).ok()
    } else {
        digits.parse::<u32>().ok()
    }
}

fn lookup_error(code: &str) -> Option<String> {
    let value = parse_code(code)?;
    if let Some(text) = system_message(value) {
        return Some(format!("0x{value:08X}  {text}"));
    }
    let table = [
        (0x8007_0002u32, "The system cannot find the file specified."),
        (0x8007_0005, "Access is denied."),
        (0x8007_0057, "The parameter is incorrect."),
        (0x8007_0070, "There is not enough space on the disk."),
        (0x8007_04C8, "The network location cannot be reached."),
        (0x8007_2EE7, "No more data is available."),
        (0x8004_100E, "Not found"),
        (0x8004_1010, "Invalid namespace"),
        (0x8004_1013, "Not supported"),
        (
            0x800_90368,
            "No credentials are available in the security package",
        ),
        (0xC000_0034, "Object name not found"),
    ];
    table
        .iter()
        .find(|(c, _)| *c == value)
        .map(|(c, text)| format!("0x{c:08X}  {text}"))
        .or_else(|| Some("Error not found".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{lookup_error, parse_code};

    #[test]
    fn a_plain_number_is_decimal_and_only_0x_means_hex() {
        // The box says "Enter a decimal or 0x hex code", so the prefix decides and nothing else does.
        assert_eq!(parse_code("70"), Some(70));
        assert_eq!(parse_code("0x70"), Some(112));
        assert_eq!(parse_code(" 0X5 "), Some(5));
        assert_eq!(parse_code("2147942405"), Some(0x8007_0005));
        assert_eq!(parse_code(""), None);
        assert_eq!(parse_code("0x"), None);
        assert_eq!(parse_code("not a code"), None);
        // A bare hex-looking code is a decimal number that happens not to be the hex value, and the
        // answer says so in hex, which is the only place a person can see the reading that was used.
        assert_eq!(parse_code("80070005"), Some(80_070_005));
    }

    #[test]
    fn a_decimal_code_reaches_the_same_message_as_the_hex_one() {
        // Same code, two spellings, one answer: the built-in list is keyed on hex.
        let decimal = lookup_error("2147942405").unwrap();
        let hex = lookup_error("0x80070005").unwrap();
        assert!(decimal.contains("Access is denied"), "{decimal}");
        assert_eq!(decimal, hex);
    }

    #[test]
    fn a_code_the_system_knows_answers_with_its_own_text() {
        if !cfg!(windows) {
            return;
        }
        // A message resource every Windows carries, so the answer does not depend on anything
        // this build knows about.
        let text = lookup_error("0x5").unwrap();
        assert!(text.starts_with("0x00000005  "), "{text}");
        assert!(text.to_lowercase().contains("access is denied"), "{text}");
        // Nothing holds this one, so the original's own phrase comes back.
        assert_eq!(
            lookup_error("0x0A11A11A").as_deref(),
            Some("Error not found")
        );
    }

    #[test]
    fn a_wmi_code_still_answers() {
        // WMI messages do not sit where FormatMessageW looks, so the built-in list carries them.
        assert!(lookup_error("0x8004100E").unwrap().ends_with("Not found"));
    }
}
