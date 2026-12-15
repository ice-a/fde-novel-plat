#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod memory;
mod model;
mod store;
mod studio;
use studio::Role as Job;
mod view;
mod workspace;
use anyhow::{Result, ensure};
use gpui_kit::component::{
    Theme, ThemeMode,
    input::{InputEvent, InputState, TextareaState},
};
use gpui_kit::{prelude::*, *};
use model::{Event, Request, SKILLS};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use serde_json::json;
use std::time::Duration;
use store::{Book, Chapter, Library, Settings, Skill, Snapshot, Store};

type Field = Entity<InputState>;
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Write,
    Split,
    Read,
    Ai,
    Directions,
    Config,
    Studio,
    Team,
    Cards,
    Summary,
    History,
    Replace,
}
#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    ConfirmStory,
    ConfirmPlan,
    Batch,
    Suggest,
    ToggleDirection(usize),
    Weave,
    AutoSuggest,
    Document(Job),
    Assign(Job),
    Generate(Job),
    AcceptDocument,
    Finalize,
    Profile(usize),
    AddProfile,
    RemoveProfile,
    Card(usize),
    AddCard,
    RemoveCard,
    Memory,
    Snapshot,
    Inspect(usize),
    Restore,
    ReplaceAll,
    Summarize,
    AcceptSummary,
    ConfirmSummary,
    Mode(Mode),
    Fold,
    Save,
    NewBook,
    NewChapter,
    Open(usize, usize),
    Delete(bool),
    Import,
    Export(u8),
    Skill(usize),
    LoadSkill,
    RemoveSkill,
    Prev,
    Thinking,
    Models,
    Pick(usize),
    Run,
    Stop,
    Apply(bool),
    Copy,
    Discard,
    Format(&'static str, &'static str),
}
struct Desk {
    batch: bool,
    branch: Option<Cmd>,
    full_chapter: bool,
    events: Entity<TextareaState>,
    length_goal: Field,
    draft_plan: String,
    document: Job,
    notes: Entity<TextareaState>,
    target: Job,
    original: String,
    draft_model: String,
    profile: Field,
    card_fields: [Field; 5],
    card: usize,
    summary: Entity<TextareaState>,
    find: Field,
    replacement: Field,
    history: Vec<store::Version>,
    version: usize,
    context: String,
    memory_preview: String,
    db: Store,
    lib: Library,
    prefs: Settings,
    dirty: bool,
    pending: Option<Task<()>>,
    error: String,
    book: Field,
    title: Field,
    search: Field,
    body: Entity<TextareaState>,
    prompt: Entity<TextareaState>,
    url: Field,
    key: Field,
    model: Field,
    seconds: Field,
    tokens: Field,
    mode: Mode,
    fold: bool,
    skill: usize,
    previous: bool,
    models: Vec<String>,
    job: u64,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    src: Option<Snapshot>,
    draft: String,
    status: String,
}
fn confirm(text: &str) -> bool {
    MessageDialog::new()
        .set_title("墨案 InkCase")
        .set_description(text)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}
fn field(v: &str, hint: &'static str, w: &mut Window, cx: &mut App) -> Field {
    cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder(hint)
            .default_value(v.to_owned())
    })
}
impl Desk {
    fn new(
        db: Store,
        lib: Library,
        prefs: Settings,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (b, _) = lib.pos();
        let book = field(&lib.books[b].title, "未命名作品", w, cx);
        let title = field(&lib.current().title, "未命名章节", w, cx);
        let search = field("", "搜索章节或正文", w, cx);
        let body = cx.new(|cx| {
            TextareaState::new(w, cx)
                .default_value(lib.current().markdown.clone())
                .placeholder("从这里开始写作…")
                .soft_wrap(true)
        });
        let prompt = cx.new(|cx| {
            TextareaState::new(w, cx)
                .placeholder("写下故事设想，或说明想修改的地方…")
                .soft_wrap(true)
        });
        let notes = cx.new(|cx| {
            TextareaState::new(w, cx)
                .default_value(lib.books[b].story.brief.clone())
                .placeholder("写下你的想法…")
                .soft_wrap(true)
        });
        let events = cx.new(|cx| {
            TextareaState::new(w, cx)
                .default_value(lib.current().notes.events.clone())
                .placeholder("粘贴时事或灵感，仅供下一章取材…")
                .soft_wrap(true)
        });
        let length_goal = field(&lib.books[b].story.target, "例如 300", w, cx);
        let url = field(&prefs.active.url, "本机端口或 HTTPS 根地址", w, cx);
        let key = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("可选，仅本次运行有效")
                .masked(true)
        });
        let model = field(&prefs.active.model, "模型 ID", w, cx);
        let tokens = field(&prefs.active.tokens, "4096", w, cx);
        let seconds = field(&prefs.active.seconds, "600", w, cx);
        let profile = field(&prefs.active.name, "配置名称", w, cx);
        let card_fields = workspace::CARD_FIELDS.map(|hint| field("", hint, w, cx));
        let summary = cx.new(|cx| {
            TextareaState::new(w, cx)
                .default_value(lib.current().summary.clone())
                .placeholder("记下事件、人物变化与待解伏笔…")
                .soft_wrap(true)
        });
        let find = field("", "查找正文", w, cx);
        let replacement = field("", "留空将删除匹配文字", w, cx);
        for f in [&find, &replacement] {
            cx.subscribe(f, |_, _, _: &InputEvent, cx| cx.notify())
                .detach()
        }
        for area in [&summary, &notes, &events] {
            cx.subscribe(area, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.changed(cx)
                }
            })
            .detach();
        }
        for f in [
            &book,
            &title,
            &url,
            &model,
            &tokens,
            &seconds,
            &profile,
            &length_goal,
        ]
        .into_iter()
        .chain(&card_fields)
        {
            cx.subscribe(f, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.changed(cx)
                }
            })
            .detach()
        }
        cx.subscribe(&body, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.changed(cx)
            }
        })
        .detach();
        cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |s, cx| {
                if !s.flush(cx) {
                    return confirm("书架保存失败。仍要放弃未保存的更改并退出吗？");
                }
                s.stop.is_none() || confirm("模型正在生成，确认停止并退出？")
            })
            .unwrap_or(true)
        });
        let desk = Self {
            batch: false,
            branch: None,
            full_chapter: false,
            events,
            length_goal,
            draft_plan: String::new(),
            document: Job::Brief,
            notes,
            target: Job::Prose,
            original: String::new(),
            draft_model: String::new(),
            profile,
            card_fields,
            card: 0,
            summary,
            find,
            replacement,
            history: vec![],
            version: 0,
            context: String::new(),
            memory_preview: String::new(),
            db,
            lib,
            prefs,
            dirty: false,
            pending: None,
            error: String::new(),
            book,
            title,
            search,
            body,
            prompt,
            url,
            key,
            model,
            seconds,
            tokens,
            mode: Mode::Studio,
            fold: false,
            skill: 0,
            previous: false,
            models: vec![],
            job: 0,
            stop: None,
            src: None,
            draft: String::new(),
            status: String::new(),
        };
        let mut desk = desk;
        desk.resume_stage(w, cx);
        desk.show_card(w, cx);
        desk
    }
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        self.pending = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |s, cx| {
                s.flush(cx);
                cx.notify()
            });
        }));
        cx.notify()
    }
    fn sync(&mut self, cx: &App) {
        let (b, c) = self.lib.pos();
        self.lib.books[b].title = self.book.read(cx).value().to_string();
        let goal = self.length_goal.read(cx).value().to_string();
        if goal != self.lib.books[b].story.target {
            self.lib.books[b].story.target = goal;
            self.lib.books[b].clear_options();
        }
        self.document.set_document(
            &mut self.lib.books[b],
            c,
            self.notes.read(cx).value().to_string(),
        );
        let ch = &mut self.lib.books[b].chapters[c];
        ch.notes.events = self.events.read(cx).value().to_string();
        ch.title = self.title.read(cx).value().to_string();
        let summary = self.summary.read(cx).value().to_string();
        if ch.summary != summary {
            ch.set_summary(summary)
        }
        if self.lib.books[b].writable(c) {
            self.lib.books[b].chapters[c].edit(self.body.read(cx).value().to_string());
        }
        if let Some(card) = self.lib.books[b].cards.get_mut(self.card) {
            let [name, identity, personality, relationships, status] = self
                .card_fields
                .each_ref()
                .map(|f| f.read(cx).value().to_string());
            let next = store::Card {
                name,
                identity,
                personality,
                relationships,
                status,
            };
            if *card != next {
                *card = next;
                self.lib.books[b].story.approval.clear();
                self.lib.books[b].clear_options();
            }
        }
        self.prefs.active.name = self.profile.read(cx).value().to_string();
        self.prefs.active.session_key = self.key.read(cx).value().to_string();
        self.prefs.active.url = self.url.read(cx).value().to_string();
        self.prefs.active.model = self.model.read(cx).value().to_string();
        self.prefs.active.tokens = self.tokens.read(cx).value().to_string();
        self.prefs.active.seconds = self.seconds.read(cx).value().to_string();
    }
    fn preview_memory(&mut self, cx: &App) {
        self.memory_preview.clear();
        if self.mode != Mode::Summary || self.prefs.memory_off {
            return;
        }
        let (b, c) = self.lib.pos();
        let ch = self.lib.current();
        let query = format!(
            "{}\n{}\n{}",
            ch.title,
            ch.markdown,
            self.prompt.read(cx).value()
        );
        self.memory_preview = studio::context(&self.lib.books[b], c, Job::Prose, &query, true);
    }
    fn flush(&mut self, cx: &App) -> bool {
        if !self.dirty {
            return true;
        }
        self.sync(cx);
        match self.db.save(&self.lib, &self.prefs, false) {
            Ok(()) => {
                self.dirty = false;
                self.preview_memory(cx);
                self.error.clear();
                true
            }
            Err(e) => {
                self.error = e.to_string();
                false
            }
        }
    }
    fn refresh(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (b, c) = self.lib.pos();
        self.card = 0;
        self.show_card(w, cx);
        self.history.clear();
        self.version = 0;
        if self.mode == Mode::History {
            if let Err(e) = self.load_history(cx) {
                self.mode = Mode::Write;
                self.status = e.to_string();
            }
        }
        let book = &self.lib.books[b];
        self.reload_notes(w, cx);
        self.events.update(cx, |s, cx| {
            s.set_value(book.chapters[c].notes.events.clone(), w, cx)
        });
        self.length_goal
            .update(cx, |s, cx| s.set_value(book.story.target.clone(), w, cx));
        self.summary.update(cx, |s, cx| {
            s.set_value(book.chapters[c].summary.clone(), w, cx)
        });
        self.book
            .update(cx, |s, cx| s.set_value(book.title.clone(), w, cx));
        self.title.update(cx, |s, cx| {
            s.set_value(book.chapters[c].title.clone(), w, cx)
        });
        self.body.update(cx, |s, cx| {
            s.set_value(book.chapters[c].markdown.clone(), w, cx)
        });
        self.search.update(cx, |s, cx| s.set_value("", w, cx));
        self.preview_memory(cx);
    }
    fn change_library(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.flush(cx), "请先备份未保存的稿件");
        let (b, c) = self.lib.pos();
        if let Cmd::Open(i, j) = cmd {
            let old = self.lib.selected.clone();
            self.lib.selected = self.lib.books[i].chapters[j].id.clone();
            if let Err(e) = self.db.save(&self.lib, &self.prefs, false) {
                self.lib.selected = old;
                return Err(e);
            }
            if self.lib.selected != old {
                self.prompt.update(cx, |s, cx| s.set_value("", w, cx));
            }
            self.refresh(w, cx);
            self.resume_stage(w, cx);
            return Ok(());
        }
        let mut lib = self.lib.clone();
        match cmd {
            Cmd::NewBook => {
                let book = Book::new("未命名作品");
                lib.selected = book.chapters[0].id.clone();
                lib.books.push(book)
            }
            Cmd::NewChapter => {
                ensure!(lib.books[b].planned(), "请先确认全书规划");
                let ch = Chapter::new(&format!("第 {} 章", lib.books[b].chapters.len() + 1), "");
                lib.selected = ch.id.clone();
                lib.books[b].chapters.push(ch)
            }
            Cmd::Delete(whole) => {
                if !confirm(if whole {
                    "删除整部作品和全部章节？此操作不可撤销。"
                } else {
                    "删除当前章节？此操作不可撤销。"
                }) {
                    return Ok(());
                }
                if whole {
                    lib.books.remove(b);
                    if lib.books.is_empty() {
                        lib.books.push(Book::new("未命名作品"))
                    }
                    lib.selected = lib.books[0].chapters[0].id.clone()
                } else {
                    let ch = &mut lib.books[b].chapters;
                    ch.remove(c);
                    if ch.is_empty() {
                        ch.push(Chapter::new("第一章", ""))
                    }
                    lib.selected = ch[c.min(ch.len() - 1)].id.clone()
                }
            }
            Cmd::Import => {
                let Some(paths) = FileDialog::new()
                    .add_filter("稿件或书架", &["txt", "md", "markdown", "json"])
                    .pick_files()
                else {
                    return Ok(());
                };
                for path in paths {
                    let raw = std::fs::read_to_string(&path)?;
                    if path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
                    {
                        lib.import(&raw)?
                    } else {
                        let chapter = Chapter::new(
                            &path.file_stem().unwrap_or_default().to_string_lossy(),
                            raw.trim_start_matches('\u{feff}'),
                        );
                        lib.selected = chapter.id.clone();
                        lib.books[b].chapters.push(chapter)
                    }
                }
            }
            _ => unreachable!(),
        }
        self.db.save(&lib, &self.prefs, true)?;
        self.lib = lib;
        self.prompt.update(cx, |s, cx| s.set_value("", w, cx));
        self.refresh(w, cx);
        self.resume_stage(w, cx);
        if self.mode == Mode::Read {
            self.mode = Mode::Write
        }
        Ok(())
    }
    fn export(&mut self, kind: u8, cx: &App) -> Result<()> {
        self.sync(cx);
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let (name, suffix, text) = match kind {
            0 => (
                &*book.chapters[c].title,
                "md",
                book.chapters[c].markdown.clone(),
            ),
            1 => (&*book.title, "md", book.export()),
            _ => ("墨案书架", "json", serde_json::to_string_pretty(&self.lib)?),
        };
        let name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        if let Some(path) = FileDialog::new()
            .set_file_name(format!("{name}.{suffix}"))
            .save_file()
        {
            std::fs::write(path, text)?;
            self.status = "已导出文件".into()
        }
        Ok(())
    }
    fn skill(&self) -> (&str, &str) {
        if self.skill < SKILLS.len() {
            SKILLS[self.skill]
        } else {
            let s = &self.prefs.skills[self.skill - SKILLS.len()];
            (&s.name, &s.body)
        }
    }
    fn run(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.stop.is_none(), "请先停止当前请求");
        ensure!(self.flush(cx), "请先解决书架保存问题");
        self.sync(cx);
        let listing = cmd == Cmd::Models;
        let branch = matches!(cmd, Cmd::Suggest | Cmd::Weave);
        let role = match cmd {
            Cmd::Batch | Cmd::Suggest | Cmd::Weave => Job::Plan,
            Cmd::Summarize => Job::Summary,
            Cmd::Generate(t) => t,
            _ => Job::for_skill(self.skill),
        };
        let cfg = if listing {
            &self.prefs.active
        } else {
            self.prefs.assigned(role)?
        };
        let model_label = format!("{} · {}", cfg.name, cfg.model);
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let ch = &book.chapters[c];
        if !listing {
            book.check_job(c, role)?;
        }
        let direction_context = if branch {
            ensure!(!self.prefs.memory_off, "请先开启长期记忆，再生成走向");
            book.direction_context(c, cmd == Cmd::Weave)?
        } else {
            String::new()
        };
        let mut context = String::new();
        let mut snapshot = None;
        let messages = if listing {
            None
        } else {
            let writing = matches!(role, Job::Prose | Job::Polish);
            let range = if writing && cmd == Cmd::Run && self.skill != model::WRITE_CHAPTER {
                self.body.read(cx).selected_range()
            } else {
                0..0
            };
            let text = if range.is_empty() {
                &ch.markdown[..]
            } else {
                &ch.markdown[range.clone()]
            };
            let prompt = self.prompt.read(cx).value();
            let req = if branch { "" } else { prompt.as_ref() };
            let previous = if self.previous && c > 0 && writing {
                let prev = &book.chapters[c - 1].markdown;
                &prev[prev.char_indices().rev().nth(999).map(|x| x.0).unwrap_or(0)..]
            } else {
                ""
            };
            if matches!(role, Job::Review | Job::Summary) {
                ensure!(!text.trim().is_empty(), "请先输入本章正文");
            }
            context = studio::context(
                book,
                c,
                role,
                &format!("{}\n{text}\n{req}\n{direction_context}", ch.title),
                !self.prefs.memory_off,
            );
            if branch {
                context.push_str(&format!("\n\n{direction_context}"));
            }
            ensure!(
                !(req.trim().is_empty()
                    && text.trim().is_empty()
                    && previous.trim().is_empty()
                    && context.is_empty()),
                "请先写下设想或正文"
            );
            let batch_instruction;
            let instruction = if cmd == Cmd::Suggest {
                studio::SUGGEST
            } else if cmd == Cmd::Weave {
                studio::WEAVE
            } else if cmd == Cmd::Batch {
                batch_instruction = book.batch_prompt();
                &batch_instruction
            } else if cmd == Cmd::Run && writing && self.skill != model::WRITE_CHAPTER {
                self.skill().1
            } else {
                role.instruction()
            };
            let length = if matches!(role, Job::Outline | Job::Plan) && cmd != Cmd::Suggest {
                studio::LENGTH
            } else {
                ""
            };
            snapshot = Some(Snapshot {
                chapter: ch.id.clone(),
                text: ch.markdown.clone(),
                range,
            });
            let input = if role == Job::Summary {
                format!("章名：{}\n正文：{text}", ch.title)
            } else {
                let excerpt = if branch {
                    studio::tail(text, 4500).to_owned()
                } else if writing || role == Job::Review {
                    text.to_owned()
                } else {
                    studio::clip(text, 1600)
                };
                format!(
                    "书名：{}\n第 {} 章「{}」\n参考资料：{context}\n上章结尾：{previous}\n本章正文或选段：{excerpt}\n作者要求：{req}",
                    book.title,
                    c + 1,
                    ch.title
                )
            };
            Some(
                json!([{"role":"system","content":format!("你负责中文小说的{}。{instruction}{length}\n{} 结合已有资料给出完整结果，不要寒暄。",role.label(),studio::GUARD)},{"role":"user","content":input}]),
            )
        };
        let request = Request::new(cfg, cfg.session_key.clone(), messages)?;
        if listing {
            self.models.clear()
        } else {
            if !self.draft.is_empty() && !confirm("重新生成将清空当前候选稿，继续吗？")
            {
                return Ok(());
            }
            self.draft.clear();
            if cmd == Cmd::Generate(Job::Prose) {
                self.skill = model::WRITE_CHAPTER;
            }
            self.src = snapshot;
            self.context = context;
            self.target = role;
            self.batch = cmd == Cmd::Batch;
            self.branch = branch.then_some(cmd);
            self.full_chapter = role == Job::Prose && self.skill == model::WRITE_CHAPTER;
            self.draft_plan = book.generation_key(c, role, self.batch);
            self.draft_plan.push_str(&direction_context);
            self.original = role.text(book, c).to_owned();
            self.draft_model = model_label;
            self.mode = Mode::Ai;
            if cmd == Cmd::Suggest {
                self.mode = Mode::Directions;
            }
        }
        self.job += 1;
        let job = self.job;
        let (stop, rx) = request.start();
        self.stop = Some(stop);
        self.status = if listing {
            "正在读取模型…"
        } else {
            "正在等待模型…"
        }
        .into();
        cx.spawn_in(w, async move |this, cx| {
            while let Ok(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(event) = rx.try_recv() {
                    batch.push(event)
                }
                if this
                    .update_in(cx, |s, _, cx| {
                        if s.job != job {
                            return;
                        }
                        for ev in batch {
                            match ev {
                                Event::Models(ids) => s.models = ids,
                                Event::Chunk(t) => {
                                    s.draft.push_str(&t);
                                    s.status = "正在生成…".into()
                                }
                                Event::Finished(msg) => {
                                    s.stop = None;
                                    if !listing {
                                        if s.branch == Some(Cmd::Suggest) {
                                            let generated = if msg == "生成完成" {
                                                s.receive_directions(cx)
                                            } else {
                                                Err(anyhow::anyhow!(msg))
                                            };
                                            s.clear_draft();
                                            s.status = generated.unwrap_or_else(|e| e.to_string());
                                            continue;
                                        }
                                        if s.draft.is_empty() {
                                            s.clear_draft()
                                        }
                                    }
                                    s.status = msg
                                }
                            }
                        }
                        cx.notify()
                    })
                    .is_err()
                {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
            }
        })
        .detach();
        Ok(())
    }
    fn action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        match cmd {
            Cmd::AutoSuggest => {
                self.prefs.suggestions_off = !self.prefs.suggestions_off;
                self.changed(cx);
            }
            Cmd::ToggleDirection(i) => {
                ensure!(
                    self.stop.is_none() && self.flush(cx),
                    "请先等待生成和保存完成"
                );
                let (b, c) = self.lib.pos();
                let book = &mut self.lib.books[b];
                book.check_next(c)?;
                let d = book.chapters[c]
                    .notes
                    .options
                    .get_mut(i)
                    .ok_or_else(|| anyhow::anyhow!("请重新生成走向"))?;
                d.selected = !d.selected;
                self.changed(cx);
            }
            Cmd::ConfirmStory | Cmd::ConfirmPlan => {
                ensure!(self.flush(cx), "请先保存规划");
                let (b, c) = self.lib.pos();
                if cmd == Cmd::ConfirmStory {
                    self.lib.books[b].confirm_story()?;
                } else {
                    self.lib.books[b].confirm_chapter(c)?;
                }
                self.changed(cx);
                ensure!(self.flush(cx), "保存确认状态失败");
                if cmd == Cmd::ConfirmStory {
                    self.open_document(Job::Plan, w, cx)?;
                } else {
                    self.skill = model::WRITE_CHAPTER;
                    self.mode = Mode::Ai;
                }
                self.prompt.update(cx, |s, cx| s.set_value("", w, cx));
                self.status = if cmd == Cmd::ConfirmStory {
                    "全书规划已确认"
                } else {
                    "本章蓝图已确认"
                }
                .into();
            }
            Cmd::Document(t) => self.open_document(t, w, cx)?,
            Cmd::Assign(t) => {
                self.prefs.toggle_assignment(t);
                self.changed(cx)
            }
            Cmd::AcceptDocument => self.accept_document(w, cx)?,
            Cmd::Finalize => {
                ensure!(self.flush(cx), "请先保存");
                let (b, c) = self.lib.pos();
                self.lib.books[b].check_job(c, Job::Prose)?;
                let ch = &mut self.lib.books[b].chapters[c];
                ensure!(!ch.markdown.trim().is_empty(), "空白章节不能定稿");
                ch.notes.finalized = !ch.notes.finalized;
                self.changed(cx)
            }
            Cmd::Mode(Mode::History) => self.load_history(cx)?,
            Cmd::Mode(m) => {
                ensure!(self.flush(cx), "请先保存");
                let (b, c) = self.lib.pos();
                if matches!(
                    m,
                    Mode::Write | Mode::Split | Mode::Summary | Mode::Replace | Mode::Directions
                ) {
                    self.lib.books[b].check_job(c, Job::Prose)?;
                }
                if m == Mode::Studio
                    && (!self.lib.books[b].planned()
                        && matches!(self.document, Job::Review | Job::Plan)
                        || !self.lib.books[b].writable(c) && self.document == Job::Review)
                {
                    self.resume_stage(w, cx);
                    return Ok(());
                }
                if m == Mode::Ai && !self.lib.books[b].writable(c) && self.src.is_none() {
                    self.resume_stage(w, cx);
                    return Ok(());
                }
                self.mode = m;
                self.preview_memory(cx)
            }
            Cmd::AddProfile | Cmd::Profile(_) | Cmd::RemoveProfile => {
                self.change_profile(cmd, w, cx)?
            }
            Cmd::AddCard | Cmd::Card(_) | Cmd::RemoveCard => self.change_card(cmd, w, cx)?,
            Cmd::Memory => {
                self.prefs.memory_off = !self.prefs.memory_off;
                self.changed(cx)
            }
            Cmd::Snapshot => {
                ensure!(self.flush(cx), "请先保存");
                self.db.commit(
                    &self.lib,
                    &self.prefs,
                    false,
                    &[&self.lib.selected],
                    "手动保存",
                )?;
                self.load_history(cx)?;
                self.status = "已保存当前版本".into()
            }
            Cmd::Inspect(i) => self.version = i,
            Cmd::Restore => self.restore(w, cx)?,
            Cmd::ReplaceAll => self.replace_all(w, cx)?,
            Cmd::AcceptSummary => self.accept_summary(w, cx)?,
            Cmd::ConfirmSummary => {
                ensure!(self.flush(cx), "请先保存");
                let (b, c) = self.lib.pos();
                self.lib.books[b].chapters[c].stale = false;
                self.changed(cx)
            }
            Cmd::Fold => self.fold = !self.fold,
            Cmd::Save => {
                if self.flush(cx) {
                    self.status = "书架已保存".into()
                }
            }
            Cmd::Open(..) | Cmd::NewBook | Cmd::NewChapter | Cmd::Delete(_) | Cmd::Import => {
                self.change_library(cmd, w, cx)?
            }
            Cmd::Export(kind) => self.export(kind, cx)?,
            Cmd::Skill(i) => {
                if self.src.is_some() && !matches!(self.target, Job::Prose | Job::Polish) {
                    ensure!(self.stop.is_none(), "请先停止生成");
                    if !self.draft.is_empty() && !confirm("切换技能将舍弃当前候选稿，继续吗？")
                    {
                        return Ok(());
                    }
                    self.clear_draft();
                }
                self.skill = i
            }
            Cmd::LoadSkill => {
                if let Some(path) = FileDialog::new()
                    .add_filter("写作技能", &["md"])
                    .pick_file()
                {
                    let skill = Skill::parse(
                        &std::fs::read_to_string(&path)?,
                        &path.file_stem().unwrap_or_default().to_string_lossy(),
                    )?;
                    self.skill = SKILLS.len() + self.prefs.skills.len();
                    self.prefs.skills.push(skill);
                    self.changed(cx)
                }
            }
            Cmd::RemoveSkill => {
                if self.skill >= SKILLS.len() && confirm("移除这项自定义技能？") {
                    self.prefs.skills.remove(self.skill - SKILLS.len());
                    self.skill = 0;
                    self.changed(cx)
                }
            }
            Cmd::Prev => self.previous = !self.previous,
            Cmd::Thinking => {
                self.prefs.active.no_thinking = !self.prefs.active.no_thinking;
                self.changed(cx)
            }
            Cmd::Pick(i) => {
                self.model
                    .update(cx, |s, cx| s.set_value(self.models[i].clone(), w, cx));
                self.changed(cx);
                self.mode = Mode::Ai
            }
            Cmd::Models
            | Cmd::Run
            | Cmd::Summarize
            | Cmd::Generate(_)
            | Cmd::Batch
            | Cmd::Suggest
            | Cmd::Weave => self.run(cmd, w, cx)?,
            Cmd::Stop => {
                if let Some(stop) = self.stop.take() {
                    self.job += 1;
                    let _ = stop.send(());
                    if self.draft.is_empty() || self.branch.is_some() {
                        self.clear_draft()
                    }
                    self.status = "已停止".into()
                }
            }
            Cmd::Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.draft.clone()));
                self.status = "已复制候选稿".into()
            }
            Cmd::Discard => {
                ensure!(self.stop.is_none(), "请先停止生成");
                self.clear_draft()
            }
            Cmd::Apply(append) => self.apply(append, w, cx)?,
            Cmd::Format(a, b) => {
                ensure!(self.flush(cx), "请先保存");
                let (book, c) = self.lib.pos();
                self.lib.books[book].check_job(c, Job::Prose)?;
                self.body.update(cx, |s, cx| {
                    let text = s.selected_text().to_string();
                    s.replace(format!("{a}{text}{b}"), w, cx);
                    s.focus(w, cx)
                });
                self.changed(cx)
            }
        }
        Ok(())
    }
    fn dispatch(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.action(cmd, w, cx) {
            self.status = e.to_string()
        }
        cx.notify()
    }
}
#[cfg(feature = "smoke")]
mod smoke;
fn main() {
    #[cfg(feature = "smoke")]
    smoke::prepare();
    let (db, lib, prefs) = match Store::open() {
        Ok(v) => v,
        Err(e) => {
            MessageDialog::new()
                .set_title("无法打开墨案书架")
                .set_description(e.to_string())
                .show();
            return;
        }
    };
    application().with_assets(assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        let bounds = Bounds::centered(None, size(px(1290.), px(820.)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(850.), px(600.))),
            titlebar: Some(TitlebarOptions {
                title: Some("墨案 InkCase".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let opened = gpui_kit::open_window(opts, cx, move |w, cx| {
            cx.new(|cx| Desk::new(db, lib, prefs, w, cx))
        });
        #[cfg(feature = "smoke")]
        smoke::run(opened.as_ref().unwrap().1.clone(), cx);
        if let Err(e) = opened {
            MessageDialog::new()
                .set_title("无法打开墨案")
                .set_description(e.to_string())
                .show();
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}
