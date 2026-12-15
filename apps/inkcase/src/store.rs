use crate::studio::{Notes, Role, Story};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, ops::Range};
use uuid::Uuid;

pub fn id() -> String {
    Uuid::new_v4().to_string()
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    pub markdown: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub stale: bool,
    #[serde(default)]
    pub notes: Notes,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub story: Story,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Library {
    pub version: u8,
    pub selected: String,
    pub books: Vec<Book>,
}
impl Chapter {
    pub fn new(title: &str, markdown: &str) -> Self {
        Self {
            id: id(),
            title: title.into(),
            markdown: markdown.into(),
            summary: String::new(),
            stale: false,
            notes: Notes::default(),
        }
    }
}
impl Book {
    pub fn new(title: &str) -> Self {
        Self {
            id: id(),
            title: title.into(),
            chapters: vec![Chapter::new("第一章", "")],
            cards: vec![],
            story: Story::default(),
        }
    }
    pub fn export(&self) -> String {
        let mut s = format!("# {}\n", self.title);
        for c in &self.chapters {
            s.push_str(&format!("\n## {}\n\n{}\n", c.title, c.markdown))
        }
        s
    }
}
impl Library {
    pub fn new() -> Self {
        let mut book = Book::new("长夜将尽");
        book.chapters = vec![
            Chapter::new(
                "故人西来",
                "城南的雨下到三更还没有停的意思。\n\n谢临安把油纸伞压得很低。巷尾的灯笼晃了两晃，一个熟悉的声音隔着雨帘问他：\n\n> 「这回打算留几日？」\n\n他没有答话。十年过去了，连青石板缝里的苔痕都换了几茬，唯独这声音，和记忆中分毫不差。\n\n**顾长风**倚在门边，手里提着一盏旧灯。风一吹，纸罩上那只墨画的白鹭便像要飞出去。\n\n「等雨停吧。」谢临安收了伞。\n\n---\n\n那场雨，一直下到了第二年春天。",
            ),
            Chapter::new(
                "灯下黑",
                "满屋的浆糊味混着陈年纸张的霉气扑面而来。\n\n他挑亮灯芯，将画轴一点点展开。",
            ),
            Chapter::new(
                "夜访城南",
                "十年前长夜侯府抄家那晚，这半卷《长街图》随他父亲一起，被埋进了火里。",
            ),
        ];
        Self {
            version: 1,
            selected: book.chapters[0].id.clone(),
            books: vec![book],
        }
    }
    pub fn pos(&self) -> (usize, usize) {
        self.books
            .iter()
            .enumerate()
            .find_map(|(b, book)| {
                book.chapters
                    .iter()
                    .position(|c| c.id == self.selected)
                    .map(|c| (b, c))
            })
            .expect("validated chapter")
    }
    pub fn current(&self) -> &Chapter {
        let (b, c) = self.pos();
        &self.books[b].chapters[c]
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "不支持的书架版本");
        let mut keys = HashSet::new();
        let mut found = false;
        for b in &self.books {
            ensure!(
                !b.id.is_empty() && keys.insert(&b.id) && !b.chapters.is_empty(),
                "作品不完整或重复"
            );
            for c in &b.chapters {
                ensure!(!c.id.is_empty() && keys.insert(&c.id), "章节标识为空或重复");
                found |= self.selected == c.id;
            }
        }
        ensure!(found, "找不到选中章节");
        Ok(())
    }
    pub fn import(&mut self, raw: &str) -> Result<()> {
        let mut src: Library = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        src.validate()?;
        for b in &mut src.books {
            b.id = id();
            for c in &mut b.chapters {
                let selected = c.id == src.selected;
                c.id = id();
                if selected {
                    self.selected = c.id.clone()
                }
            }
        }
        self.books.extend(src.books);
        Ok(())
    }
}
#[derive(Default, Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Card {
    pub name: String,
    pub identity: String,
    pub personality: String,
    pub relationships: String,
    pub status: String,
}
impl Chapter {
    pub fn edit(&mut self, text: String) {
        if self.markdown != text {
            self.notes.finalized = false;
            self.notes.options.clear();
            self.stale = !self.summary.trim().is_empty();
            self.markdown = text;
        }
    }
    pub fn set_summary(&mut self, text: String) {
        self.summary = text;
        self.stale = false;
    }
}
#[derive(Clone)]
pub struct Snapshot {
    pub chapter: String,
    pub text: String,
    pub range: Range<usize>,
}
impl Snapshot {
    pub fn apply(&self, current: &Chapter, output: &str, append: bool) -> Result<String> {
        ensure!(
            current.id == self.chapter && current.markdown == self.text,
            "原章节已改变，请复制候选稿或重新生成"
        );
        ensure!(!output.trim().is_empty(), "候选稿为空");
        if append {
            let sep = if self.text.is_empty() || self.text.ends_with("\n\n") {
                ""
            } else if self.text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            return Ok(format!("{}{sep}{output}", self.text));
        }
        if self.range.is_empty() {
            return Ok(output.into());
        }
        let mut text = self.text.clone();
        ensure!(text.get(self.range.clone()).is_some(), "选区无效");
        text.replace_range(self.range.clone(), output);
        Ok(text)
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Skill {
    pub name: String,
    pub body: String,
}
impl Skill {
    pub fn parse(raw: &str, fallback: &str) -> Result<Self> {
        let normalized = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let mut body = normalized.trim();
        let mut name = None;
        if let Some(rest) = body.strip_prefix("---\n") {
            let end = rest
                .lines()
                .scan(0, |offset, line| {
                    let start = *offset;
                    *offset += line.len() + 1;
                    Some((start, line))
                })
                .find(|(_, l)| l.trim_end() == "---")
                .context("技能缺少结束标记")?;
            name = rest[..end.0]
                .lines()
                .find_map(|l| l.strip_prefix("name:"))
                .map(|s| s.trim().trim_matches(['\'', '"']));
            body = rest[end.0 + end.1.len()..].trim();
        }
        ensure!(
            !body.is_empty() && !body.contains('\0') && body.chars().count() <= 64000,
            "技能为空、过长或格式错误"
        );
        let name = name
            .filter(|v| !v.is_empty())
            .or_else(|| body.lines().find_map(|l| l.strip_prefix("# ")))
            .unwrap_or(fallback);
        Ok(Self {
            name: name.chars().take(60).collect(),
            body: body.into(),
        })
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Profile {
    #[serde(rename = "profile_id")]
    pub id: String,
    pub name: String,
    pub url: String,
    pub model: String,
    pub tokens: String,
    pub seconds: String,
    pub no_thinking: bool,
    #[serde(skip)]
    pub session_key: String,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: id(),
            name: "默认配置".into(),
            url: "http://127.0.0.1:3425/v1".into(),
            model: "auto/glm-5.3-flash".into(),
            tokens: "4096".into(),
            seconds: "600".into(),
            no_thinking: true,
            session_key: String::new(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Settings {
    #[serde(flatten)]
    pub active: Profile,
    pub profiles: Vec<Profile>,
    pub skills: Vec<Skill>,
    pub memory_off: bool,
    pub suggestions_off: bool,
    pub routes: std::collections::BTreeMap<Role, String>,
}
impl Settings {
    pub fn switch(&mut self, index: usize) {
        std::mem::swap(&mut self.active, &mut self.profiles[index]);
    }
    pub fn duplicate(&mut self) {
        self.profiles.push(self.active.clone());
        self.active.id = id();
        self.active.session_key.clear();
        self.active.name = format!("配置 {}", self.profiles.len() + 1);
    }
}
pub struct Version {
    pub id: i64,
    pub date: String,
    pub reason: String,
    pub chapter: Chapter,
}
fn read_notes(row: &rusqlite::Row<'_>, i: usize) -> rusqlite::Result<Notes> {
    serde_json::from_str(&row.get::<_, String>(i)?).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, Box::new(e))
    })
}
pub struct Store {
    conn: Connection,
    rev: i64,
}
impl Store {
    pub fn open() -> Result<(Self, Library, Settings)> {
        let root = std::env::var_os("INKCASE_DATA_DIR")
            .map(std::path::PathBuf::from)
            .or_else(|| dirs::data_local_dir().map(|d| d.join("InkCase")))
            .context("无法定位本地目录")?;
        std::fs::create_dir_all(&root)?;
        Self::load(Connection::open(root.join("inkcase.sqlite3"))?)
    }
    fn load(conn: Connection) -> Result<(Self, Library, Settings)> {
        conn.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE IF NOT EXISTS state(singleton INTEGER PRIMARY KEY CHECK(singleton=1),rev INTEGER,selected TEXT,settings TEXT);CREATE TABLE IF NOT EXISTS books(id TEXT PRIMARY KEY,title TEXT,idx INTEGER);CREATE TABLE IF NOT EXISTS chapters(id TEXT PRIMARY KEY,book TEXT REFERENCES books(id) ON DELETE CASCADE,idx INTEGER,title TEXT,body TEXT);")?;
        // Upgrade existing native libraries without recreating their content.
        let upgrade = conn.unchecked_transaction()?;
        // Structural saves rebuild books and chapters, so purge orphan versions only after reinsertion.
        upgrade.execute_batch("CREATE TABLE IF NOT EXISTS versions(id INTEGER PRIMARY KEY AUTOINCREMENT, chapter TEXT NOT NULL, created TEXT DEFAULT CURRENT_TIMESTAMP,reason TEXT NOT NULL,title TEXT,body TEXT,summary TEXT,stale INTEGER); CREATE INDEX IF NOT EXISTS versions_by_chapter ON versions(chapter,id)")?;
        for (table, col, default) in [
            ("books", "story", "TEXT NOT NULL DEFAULT '{}'"),
            ("chapters", "notes", "TEXT NOT NULL DEFAULT '{}'"),
            ("versions", "notes", "TEXT NOT NULL DEFAULT '{}'"),
            ("books", "cards", "TEXT NOT NULL DEFAULT '[]'"),
            ("chapters", "summary", "TEXT NOT NULL DEFAULT ''"),
            ("chapters", "stale", "INTEGER NOT NULL DEFAULT 0"),
        ] {
            if !upgrade.column_exists(None, table, col)? {
                upgrade
                    .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {col} {default}"))?;
            }
        }
        upgrade.commit()?;
        let state: Option<(i64, String, String)> = conn
            .query_row(
                "SELECT rev,selected,settings FROM state WHERE singleton=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((rev, selected, json)) = state else {
            let mut s = Self { conn, rev: 0 };
            let lib = Library::new();
            let prefs = Settings::default();
            s.save(&lib, &prefs, true)?;
            return Ok((s, lib, prefs));
        };
        let mut books = Vec::new();
        let rows = conn
            .prepare("SELECT id,title,cards,story FROM books ORDER BY idx")?
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (id, title, cards, story) in rows {
            books.push(Book {
                id,
                title,
                cards: serde_json::from_str(&cards)?,
                story: serde_json::from_str(&story)?,
                chapters: vec![],
            });
        }
        for b in &mut books {
            b.chapters = conn
                .prepare(
                    "SELECT id,title,body,summary,stale,notes FROM chapters WHERE book=? ORDER BY idx",
                )?
                .query_map([&b.id], |r| {
                    Ok(Chapter {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        markdown: r.get(2)?,
                        summary: r.get(3)?,
                        stale: r.get(4)?,notes:read_notes(r,5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
        }
        let lib = Library {
            version: 1,
            books,
            selected,
        };
        lib.validate()?;
        Ok((Self { conn, rev }, lib, serde_json::from_str(&json)?))
    }
    // Structural edits use a full transaction. Typing only updates the active chapter.
    pub fn save(&mut self, lib: &Library, prefs: &Settings, structure: bool) -> Result<()> {
        self.commit(lib, prefs, structure, &[], "")
    }
    pub fn history(&self, chapter: &str) -> Result<Vec<Version>> {
        Ok(self.conn.prepare("SELECT id,datetime(created,'localtime'),reason,title,body,summary,stale,notes FROM versions WHERE chapter=? ORDER BY id DESC")?.query_map([chapter], |r|Ok(Version{id:r.get(0)?,date:r.get(1)?,reason:r.get(2)?,chapter:Chapter{id:chapter.into(),title:r.get(3)?,markdown:r.get(4)?,summary:r.get(5)?,stale:r.get(6)?,notes:read_notes(r,7)?}}))?.collect::<rusqlite::Result<_>>()?)
    }
    // Save the pre-edit versions and their replacement together, after the revision check.
    pub fn commit(
        &mut self,
        lib: &Library,
        prefs: &Settings,
        structure: bool,
        before: &[&str],
        reason: &str,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let cfg = serde_json::to_string(prefs)?;
        if self.rev == 0 {
            tx.execute(
                "INSERT INTO state VALUES(1,1,?,?)",
                params![lib.selected, cfg],
            )?;
        } else {
            ensure!(
                tx.execute(
                    "UPDATE state SET rev=rev+1,selected=?,settings=? WHERE rev=?",
                    params![lib.selected, cfg, self.rev]
                )? == 1,
                "其他窗口修改了书架，请先备份再重开"
            );
        }
        for id in before {
            ensure!(tx.execute("INSERT INTO versions(chapter,reason,title,body,summary,stale,notes) SELECT id,?,title,body,summary,stale,notes FROM chapters WHERE id=?",params![reason,id])?==1,"找不到原章节");
            tx.execute("DELETE FROM versions WHERE chapter=?1 AND id NOT IN (SELECT id FROM versions WHERE chapter=?1 ORDER BY id DESC LIMIT 30)",[id])?;
        }
        if structure {
            lib.validate()?;
            tx.execute("DELETE FROM books", [])?;
            for (i, b) in lib.books.iter().enumerate() {
                tx.execute(
                    "INSERT INTO books(id,title,idx,cards,story) VALUES(?,?,?,?,?)",
                    params![
                        b.id,
                        b.title,
                        i as i64,
                        serde_json::to_string(&b.cards)?,
                        serde_json::to_string(&b.story)?
                    ],
                )?;
                for (j, c) in b.chapters.iter().enumerate() {
                    tx.execute("INSERT INTO chapters(id,book,idx,title,body,summary,stale,notes) VALUES(?,?,?,?,?,?,?,?)",params![c.id,b.id,j as i64,c.title,c.markdown,c.summary,c.stale,serde_json::to_string(&c.notes)?])?;
                }
            }
            tx.execute(
                "DELETE FROM versions WHERE chapter NOT IN (SELECT id FROM chapters)",
                [],
            )?;
        } else {
            let (b, c) = lib.pos();
            let book = &lib.books[b];
            let chapter = &book.chapters[c];
            tx.execute(
                "UPDATE books SET title=?, cards=?,story=? WHERE id=?",
                params![
                    book.title,
                    serde_json::to_string(&book.cards)?,
                    serde_json::to_string(&book.story)?,
                    book.id
                ],
            )?;
            ensure!(
                tx.execute(
                    "UPDATE chapters SET title=?,body=?,summary=?,stale=?,notes=? WHERE id=?",
                    params![
                        chapter.title,
                        chapter.markdown,
                        chapter.summary,
                        chapter.stale,
                        serde_json::to_string(&chapter.notes)?,
                        chapter.id
                    ]
                )? == 1,
                "找不到当前章节"
            );
        }
        tx.commit()?;
        self.rev += 1;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn storage() -> Result<()> {
        let (mut db, mut lib, p) = Store::load(Connection::open_in_memory()?)?;
        let data = serde_json::to_string(&lib)?;
        lib.import(&data)?;
        lib.validate()?;
        assert_eq!(lib.books.len(), 2);
        db.save(&lib, &p, true)?;
        lib.books[1].chapters[0].markdown = "云海初晴".repeat(5000);
        db.save(&lib, &p, false)?;
        let (mut db, loaded, _) = Store::load(db.conn)?;
        assert_eq!(loaded.current().markdown, lib.current().markdown);
        db.rev -= 1;
        assert!(db.save(&lib, &p, true).is_err());
        Ok(())
    }
    #[test]
    fn reject_invalid_backup() {
        let mut lib = Library::new();
        lib.selected = "missing".into();
        assert!(lib.validate().is_err())
    }
    #[test]
    fn safe_replace() {
        let mut c = Chapter::new("a", "雨后天晴");
        let src = Snapshot {
            chapter: c.id.clone(),
            text: c.markdown.clone(),
            range: 6..12,
        };
        assert_eq!(src.apply(&c, "初晴", false).unwrap(), "雨后初晴");
        c.markdown.clear();
        assert!(src.apply(&c, "初晴", false).is_err());
    }
    #[test]
    fn parse_skill() {
        assert!(Skill::parse("---\nname: x\n---\n", "a").is_err());
        assert_eq!(
            Skill::parse(
                include_str!("../../../docs/skills/dialogue/SKILL.md"),
                "fallback"
            )
            .unwrap()
            .name,
            "对话潜台词"
        );
    }

    #[test]
    fn previous_native_schema() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(r#"CREATE TABLE state(singleton INTEGER PRIMARY KEY,rev INTEGER,selected TEXT,settings TEXT);
 CREATE TABLE books(id TEXT PRIMARY KEY,title TEXT,idx INTEGER);
 CREATE TABLE chapters(id TEXT PRIMARY KEY,book TEXT REFERENCES books(id) ON DELETE CASCADE,idx INTEGER,title TEXT,body TEXT);
 INSERT INTO state VALUES(1,5,'c','{"url":"9012","model":"custom","no_thinking":false}');
 INSERT INTO books VALUES('b','老书',0);INSERT INTO chapters VALUES('c','b',0,'开篇','昔日');"#)?;
        let (db, lib, p) = Store::load(db)?;
        assert_eq!(lib.current().markdown, "昔日");
        assert!(lib.current().summary.is_empty());
        assert!(lib.books[0].cards.is_empty());
        assert_eq!(p.active.model, "custom");
        assert!(!p.active.no_thinking);
        assert_eq!(p.active.url, "9012");
        assert!(p.profiles.is_empty());
        assert_eq!(db.rev, 5);
        let mut backup = lib.clone();
        backup.import(r#"{"version":1,"selected":"c","books":[{"id":"b","title":"旧版","chapters":[{"id":"c","title":"开头","markdown":"一"}]}]}"#)?;
        assert_eq!(backup.current().markdown, "一");
        Ok(())
    }
    #[test]
    fn roundtrip_profiles_and_notes() -> Result<()> {
        let (mut db, mut lib, mut p) = Store::load(Connection::open_in_memory()?)?;
        lib.books[0].story.world = "岛屿漂移".into();
        lib.books[0].chapters[0].notes.plan = "进入港口".into();
        lib.books[0].chapters[0].notes.finalized = true;
        p.toggle_assignment(Role::Outline);
        lib.books[0].cards.push(Card {
            name: "沈静".into(),
            status: "归来".into(),
            ..Default::default()
        });
        lib.books[0].chapters[0].set_summary("故人归来".into());
        p.active.session_key = "session-only-1".into();
        p.duplicate();
        assert!(p.active.session_key.is_empty());
        p.active.model = "test-2".into();
        p.toggle_assignment(Role::World);
        p.active.session_key = "session-only-2".into();
        p.switch(0);
        assert_eq!(p.active.session_key, "session-only-1");
        assert!(!serde_json::to_string(&p)?.contains("session-only"));
        db.save(&lib, &p, false)?;
        let (_, mut loaded, p) = Store::load(db.conn)?;
        assert!(p.active.session_key.is_empty() && p.profiles[0].session_key.is_empty());
        assert_eq!(p.profiles[0].model, "test-2");
        assert_eq!(p.assigned(Role::World)?.model, "test-2");
        assert_eq!(p.assigned(Role::Outline)?.id, p.active.id);
        assert_eq!(p.assigned(Role::Prose)?.id, p.active.id);
        assert_eq!(loaded.books[0].story.world, "岛屿漂移");
        assert_eq!(loaded.current().notes.plan, "进入港口");
        assert_eq!(loaded.books[0].cards, lib.books[0].cards);
        assert_eq!(loaded.current().summary, "故人归来");
        loaded.import(&serde_json::to_string(&lib)?)?;
        assert_eq!(loaded.books[1].cards, lib.books[0].cards);
        assert_eq!(loaded.books[1].story, lib.books[0].story);
        assert!(loaded.current().notes.finalized);
        assert_eq!(loaded.current().summary, "故人归来");
        assert_ne!(lib.selected, loaded.selected);
        Ok(())
    }
    #[test]
    fn atomic_versions_and_restore() -> Result<()> {
        let (mut db, mut lib, p) = Store::load(Connection::open_in_memory()?)?;
        let id = lib.selected.clone();
        let old = lib.current().markdown.clone();
        lib.books[0].chapters[0].edit("新正文".into());
        assert!(
            db.commit(&lib, &p, true, &[&id, "missing"], "故障")
                .is_err()
        );
        assert!(db.history(&id)?.is_empty());
        db.commit(&lib, &p, false, &[&id], "AI 写入")?;
        db.save(&lib, &p, true)?;
        let v = db.history(&id)?.remove(0);
        assert_eq!(v.chapter.markdown, old);
        lib.books[0].chapters[0] = v.chapter;
        db.commit(&lib, &p, false, &[&id], "恢复")?;
        let (mut db, lib, p) = Store::load(db.conn)?;
        assert_eq!(lib.current().markdown, old);
        assert_eq!(db.history(&id)?[0].chapter.markdown, "新正文");
        for _ in 0..32 {
            db.commit(&lib, &p, false, &[&id], "快照")?
        }
        assert_eq!(db.history(&id)?.len(), 30);
        Ok(())
    }
    #[test]
    fn batch_undo_per_chapter() -> Result<()> {
        let (mut db, mut lib, p) = Store::load(Connection::open_in_memory()?)?;
        let before = lib.clone();
        let ids = lib.books[0].replace("十年", "五年");
        assert_eq!(ids.len(), 2);
        db.commit(
            &lib,
            &p,
            true,
            &ids.iter().map(String::as_str).collect::<Vec<_>>(),
            "替换前",
        )?;
        let (mut db, mut current, p) = Store::load(db.conn)?;
        for (i, ch) in before.books[0].chapters.iter().enumerate() {
            let v = db.history(&ch.id)?;
            if i == 1 {
                assert!(v.is_empty())
            } else {
                assert_eq!(v[0].chapter.markdown, ch.markdown);
                assert!(current.books[0].chapters[i].markdown.contains("五年"));
            }
        }
        let removed = current.books[0].chapters.pop().unwrap();
        db.save(&current, &p, true)?;
        assert!(db.history(&removed.id)?.is_empty());
        assert_eq!(db.history(&current.selected)?.len(), 1);
        Ok(())
    }
}
