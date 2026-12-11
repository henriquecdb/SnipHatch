#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;

use eframe::egui::{self, Color32, Key, TextEdit};
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use regex::Regex;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::mpsc};
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};

#[derive(Clone, Default, Serialize, Deserialize)]
struct Snippet {
    #[serde(skip)]
    id: i64,
    title: String,
    language: String,
    tags: String,
    body: String,
    favorite: bool,
}

struct App {
    db: Connection,
    snippets: Vec<Snippet>,
    selected: Option<Snippet>,
    query: String,
    favorites: bool,
    status: String,
    quick: bool,
    cursor: usize,
    focus_search: bool,
    fields: Option<(String, BTreeMap<String, String>)>,
    hotkey_events: mpsc::Receiver<()>,
    placeholders: Regex,
    syntaxes: SyntaxSet,
    themes: ThemeSet,
    _hotkeys: Option<GlobalHotKeyManager>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, db: Connection) -> Self {
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::WHITE;
        visuals.selection.bg_fill = Color32::from_rgb(213, 230, 255);
        cc.egui_ctx.set_visuals(visuals);
        let (sender, hotkey_events) = mpsc::channel();
        let context = cc.egui_ctx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed && sender.send(()).is_ok() {
                context.request_repaint();
            }
        }));
        let hotkeys = GlobalHotKeyManager::new().and_then(|manager| {
            manager.register(HotKey::new(
                Some(Modifiers::CONTROL | Modifiers::SHIFT),
                Code::Space,
            ))?;
            Ok(manager)
        });
        let status = match &hotkeys {
            Ok(_) => "Ctrl+Shift+Espaço abre a busca rápida".into(),
            Err(err) => format!("Atalho global indisponível: {err}"),
        };
        let mut app = Self {
            db,
            snippets: Vec::new(),
            selected: None,
            query: String::new(),
            favorites: false,
            status,
            quick: false,
            cursor: 0,
            focus_search: true,
            fields: None,
            hotkey_events,
            placeholders: Regex::new(r"\{\{([a-zA-Z_][a-zA-Z_0-9]*)\}\}").unwrap(),
            syntaxes: SyntaxSet::load_defaults_newlines(),
            themes: ThemeSet::load_defaults(),
            _hotkeys: hotkeys.ok(),
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        match self.search() {
            Ok(snippets) => self.snippets = snippets,
            Err(err) => self.status = format!("Erro na busca: {err}"),
        }
        self.cursor = self.cursor.min(self.snippets.len().saturating_sub(1));
    }

    fn search(&self) -> rusqlite::Result<Vec<Snippet>> {
        let query = self.query.trim();
        let sql = if query.is_empty() {
            "SELECT id,title,language,tags,body,favorite FROM snippets WHERE (NOT ?2 OR favorite) AND ?1 ORDER BY favorite DESC, id DESC LIMIT 200"
        } else {
            "SELECT s.id,s.title,s.language,s.tags,s.body,s.favorite FROM snippets_fts JOIN snippets s ON s.id=snippets_fts.rowid WHERE snippets_fts MATCH ?1 AND (NOT ?2 OR s.favorite) ORDER BY rank LIMIT 200"
        };
        let safe = query
            .split_whitespace()
            .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" ");
        let mut stmt = self.db.prepare_cached(sql)?;
        stmt.query_map(
            params![if query.is_empty() { "1" } else { &safe }, self.favorites],
            |row| {
                Ok(Snippet {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    language: row.get(2)?,
                    tags: row.get(3)?,
                    body: row.get(4)?,
                    favorite: row.get(5)?,
                })
            },
        )?
        .collect()
    }

    fn save(&mut self) {
        let Some(s) = self.selected.as_mut() else {
            return;
        };
        if s.title.trim().is_empty() {
            self.status = "Preencha o título.".into();
            return;
        }
        match write_snippet(&self.db, s) {
            Ok(()) => {
                self.status = "Snippet salvo.".into();
                self.reload();
            }
            Err(err) => self.status = format!("Erro ao salvar: {err}"),
        }
    }

    fn start_copy(&mut self, ctx: &egui::Context, snippet: Snippet) {
        let fields: BTreeMap<_, _> = self
            .placeholders
            .captures_iter(&snippet.body)
            .map(|capture| (capture[1].to_owned(), String::new()))
            .collect();
        if fields.is_empty() {
            self.copy(ctx, snippet.body);
        } else {
            self.fields = Some((snippet.body, fields));
        }
    }

    fn copy(&mut self, ctx: &egui::Context, body: String) {
        ctx.copy_text(body);
        self.status = "Copiado.".into();
        self.close_quick(ctx);
    }

    fn close_quick(&mut self, ctx: &egui::Context) {
        if self.quick {
            self.quick = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1040., 680.)));
        }
    }

    fn export(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("sniphatch.json")
            .save_file()
        else {
            return Ok(());
        };
        let mut stmt = self
            .db
            .prepare_cached("SELECT title,language,tags,body,favorite FROM snippets ORDER BY id")?;
        let items = stmt
            .query_map([], |row| {
                Ok(Snippet {
                    id: 0,
                    title: row.get(0)?,
                    language: row.get(1)?,
                    tags: row.get(2)?,
                    body: row.get(3)?,
                    favorite: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        std::fs::write(path, serde_json::to_vec_pretty(&items)?)?;
        self.status = format!("{} snippets exportados.", items.len());
        Ok(())
    }

    fn import(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return Ok(());
        };
        let items: Vec<Snippet> = serde_json::from_slice(&std::fs::read(path)?)?;
        if items.iter().any(|s| s.title.trim().is_empty()) {
            return Err("O arquivo contém um snippet sem título.".into());
        }
        let transaction = self.db.transaction()?;
        let count = items.len();
        for mut snippet in items {
            write_snippet(&transaction, &mut snippet)?;
        }
        transaction.commit()?;
        self.reload();
        self.status = format!("{count} snippets importados.");
        Ok(())
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.hotkey_events.try_iter().count() > 0 {
            self.quick = true;
            self.focus_search = true;
            self.query.clear();
            self.cursor = 0;
            self.reload();
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(580., 420.)));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.heading("SnipHatch");
                if !self.quick {
                    if ui.button("Novo snippet").clicked() {
                        self.selected = Some(Snippet::default());
                    }
                    if ui.button("Importar").clicked() {
                        if let Err(err) = self.import() {
                            self.status = format!("Erro ao importar: {err}");
                        }
                    }
                    if ui.button("Exportar").clicked() {
                        if let Err(err) = self.export() {
                            self.status = format!("Erro ao exportar: {err}");
                        }
                    }
                }
            });
            ui.add_space(8.);
            ui.horizontal(|ui| {
                let search = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text("Buscar código, título ou tag…")
                        .desired_width(360.),
                );
                if self.focus_search {
                    search.request_focus();
                    self.focus_search = false;
                }
                let toggled = ui.toggle_value(&mut self.favorites, "Favoritos").changed();
                if search.changed() || toggled {
                    self.cursor = 0;
                    self.reload();
                }
            });
            ui.add_space(10.);
        });

        if self.quick {
            if self.fields.is_none() {
                if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                    self.cursor = (self.cursor + 1).min(self.snippets.len().saturating_sub(1));
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                    self.cursor = self.cursor.saturating_sub(1);
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.close_quick(ctx);
                }
                if ctx.input(|i| i.key_pressed(Key::Enter)) {
                    if let Some(item) = self.snippets.get(self.cursor).cloned() {
                        self.start_copy(ctx, item);
                    }
                }
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut picked = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.snippets.is_empty() {
                        ui.label("Nenhum snippet encontrado.");
                    }
                    for (index, item) in self.snippets.iter().enumerate() {
                        if ui
                            .selectable_label(index == self.cursor, &item.title)
                            .clicked()
                        {
                            picked = Some(item.clone());
                        }
                    }
                });
                if let Some(item) = picked {
                    self.start_copy(ctx, item);
                }
            });
        } else {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::S)) {
                self.save();
            }
            egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
                ui.label(&self.status);
            });
            egui::SidePanel::left("library")
                .default_width(260.)
                .show(ctx, |ui| {
                    ui.heading("Biblioteca");
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.snippets.is_empty() {
                            ui.label("Nenhum snippet encontrado.");
                        }
                        for item in &self.snippets {
                            let active = self.selected.as_ref().is_some_and(|s| s.id == item.id);
                            let label = if item.favorite {
                                format!("★  {}", item.title)
                            } else {
                                item.title.clone()
                            };
                            if ui.selectable_label(active, label).clicked() {
                                self.selected = Some(item.clone());
                            }
                        }
                    });
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                let Some(snippet) = self.selected.as_mut() else {
                    ui.heading("Sua biblioteca de código");
                    ui.label("Selecione um snippet ou crie o primeiro.");
                    return;
                };
                ui.label("Título");
                ui.add(TextEdit::singleline(&mut snippet.title).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut snippet.language)
                            .hint_text("Detectar automaticamente")
                            .desired_width(150.),
                    );
                    ui.add(
                        TextEdit::singleline(&mut snippet.tags)
                            .hint_text("Tags separadas por vírgulas")
                            .desired_width(220.),
                    );
                    ui.checkbox(&mut snippet.favorite, "Favorito");
                });
                ui.add_space(8.);
                let mut save = false;
                let mut copy = false;
                let mut delete = false;
                ui.horizontal(|ui| {
                    save = ui.button("Salvar").clicked();
                    copy = ui.button("Copiar").clicked();
                    if snippet.id != 0 {
                        delete = ui.button("Excluir…").clicked();
                    }
                });
                ui.add_space(8.);
                if delete
                    && rfd::MessageDialog::new()
                        .set_title("Excluir snippet")
                        .set_description("Excluir este snippet da biblioteca?")
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes
                {
                    match self
                        .db
                        .execute("DELETE FROM snippets WHERE id=?1", [snippet.id])
                    {
                        Ok(_) => {
                            self.selected = None;
                            self.reload();
                            self.status = "Snippet excluído.".into();
                        }
                        Err(err) => self.status = format!("Erro ao excluir: {err}"),
                    }
                    return;
                }
                let syntaxes = &self.syntaxes;
                let detected = editor::syntax(syntaxes, &snippet.language, &snippet.body);
                let mode = if snippet.language.trim().is_empty() {
                    "Automática"
                } else {
                    "Manual"
                };
                ui.label(format!("{mode} · {}", detected.name));
                let language = &snippet.language;
                let theme = &self.themes.themes["InspiredGitHub"];
                let mut layout = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _: f32| {
                    let mut job = egui::text::LayoutJob::default();
                    let syntax = editor::syntax(syntaxes, language, buffer.as_str());
                    let mut highlighter = HighlightLines::new(syntax, theme);
                    for line in LinesWithEndings::from(buffer.as_str()) {
                        if let Ok(ranges) = highlighter.highlight_line(line, syntaxes) {
                            for (style, text) in ranges {
                                let color = style.foreground;
                                job.append(
                                    text,
                                    0.,
                                    egui::TextFormat {
                                        color: Color32::from_rgb(color.r, color.g, color.b),
                                        font_id: egui::FontId::monospace(14.),
                                        ..Default::default()
                                    },
                                );
                            }
                        } else {
                            job.append(
                                line,
                                0.,
                                egui::TextFormat::simple(
                                    egui::FontId::monospace(14.),
                                    Color32::BLACK,
                                ),
                            );
                        }
                    }
                    ui.fonts(|fonts| fonts.layout_job(job))
                };
                egui::ScrollArea::both().show(ui, |ui| {
                    let editor_id = ui.make_persistent_id(("snippet-code", snippet.id));
                    editor::prepare_input(ui, editor_id, &snippet.body);
                    ui.add(
                        TextEdit::multiline(&mut snippet.body)
                            .id(editor_id)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(18)
                            .layouter(&mut layout),
                    );
                });
                if copy {
                    let item = snippet.clone();
                    self.start_copy(ctx, item);
                }
                if save {
                    self.save();
                }
            });
        }

        if let Some((template, fields)) = &mut self.fields {
            let mut confirm = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("parameters")).show(ctx, |ui| {
                ui.heading("Preencher campos");
                for (name, value) in fields.iter_mut() {
                    ui.label(name);
                    ui.text_edit_singleline(value);
                }
                ui.horizontal(|ui| {
                    confirm = ui.button("Copiar").clicked();
                    cancel = ui.button("Cancelar").clicked();
                });
            });
            if confirm {
                {
                    let body = self
                        .placeholders
                        .replace_all(template, |capture: &regex::Captures<'_>| {
                            fields[&capture[1]].clone()
                        })
                        .into_owned();
                    self.copy(ctx, body);
                }
                self.fields = None;
            } else if cancel {
                self.fields = None;
            }
        }
    }
}

fn write_snippet(db: &Connection, snippet: &mut Snippet) -> rusqlite::Result<()> {
    let values = params![
        snippet.title,
        snippet.language,
        snippet.tags,
        snippet.body,
        snippet.favorite
    ];
    if snippet.id == 0 {
        db.execute(
            "INSERT INTO snippets(title,language,tags,body,favorite) VALUES (?1,?2,?3,?4,?5)",
            values,
        )?;
        snippet.id = db.last_insert_rowid();
    } else {
        db.execute(
            "UPDATE snippets SET title=?1,language=?2,tags=?3,body=?4,favorite=?5 WHERE id=?6",
            params![
                snippet.title,
                snippet.language,
                snippet.tags,
                snippet.body,
                snippet.favorite,
                snippet.id
            ],
        )?;
    }
    Ok(())
}

fn open_library() -> Result<Connection, Box<dyn std::error::Error>> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA indisponível")?;
    let folder = PathBuf::from(base).join("SnipHatch");
    std::fs::create_dir_all(&folder)?;
    let db = Connection::open(folder.join("library.sqlite3"))?;
    db.execute_batch(include_str!("schema.sql"))?;
    Ok(db)
}

fn main() -> eframe::Result {
    let db = match open_library() {
        Ok(db) => db,
        Err(err) => {
            rfd::MessageDialog::new()
                .set_title("SnipHatch")
                .set_description(format!("Não foi possível abrir a biblioteca: {err}"))
                .show();
            return Ok(());
        }
    };
    let image = image::load_from_memory_with_format(
        include_bytes!("../assets/sniphatch.ico"),
        image::ImageFormat::Ico,
    )
    .expect("invalid bundled SnipHatch icon")
    .into_rgba8();
    let (width, height) = image.dimensions();
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: image.into_raw(),
                width,
                height,
            })
            .with_inner_size([1040., 680.])
            .with_min_inner_size([460., 350.]),
        ..Default::default()
    };
    eframe::run_native(
        "SnipHatch",
        native,
        Box::new(move |cc| Ok(Box::new(App::new(cc, db)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_text_index_tracks_edits_and_deletion() -> rusqlite::Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(include_str!("schema.sql"))?;
        let mut snippet = Snippet {
            title: "Greeting".into(),
            body: "println!(\"hello\");".into(),
            ..Default::default()
        };
        let matches = |query: &str| -> rusqlite::Result<i64> {
            db.query_row(
                "SELECT count(*) FROM snippets_fts WHERE snippets_fts MATCH ?1",
                [query],
                |row| row.get(0),
            )
        };

        write_snippet(&db, &mut snippet)?;
        assert_eq!(matches("hello")?, 1);
        snippet.body = "println!(\"goodbye\");".into();
        write_snippet(&db, &mut snippet)?;
        assert_eq!(matches("hello")?, 0);
        assert_eq!(matches("goodbye")?, 1);

        db.execute("DELETE FROM snippets WHERE id=?1", [snippet.id])?;
        assert_eq!(matches("goodbye")?, 0);
        Ok(())
    }
}
