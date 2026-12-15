use super::*;
pub const CARD_FIELDS: [&str; 5] = ["姓名", "身份与目标", "性格", "人物关系", "当前状态"];
impl Desk {
    pub fn resume_stage(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        if book.writable(c) {
            self.mode = Mode::Ai;
            return;
        }
        let next = if book.planned() {
            Job::Plan
        } else {
            book.missing().first().copied().unwrap_or(Job::Brief)
        };
        self.mode = if next == Job::Cast {
            Mode::Cards
        } else {
            Mode::Studio
        };
        self.document = if next == Job::Cast { Job::Brief } else { next };
        self.reload_notes(w, cx);
    }
    fn check_draft(&self) -> Result<()> {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        book.check_job(c, self.target)?;
        let mut key = book.generation_key(c, self.target, self.batch);
        if let Some(cmd) = self.branch {
            key.push_str(&book.direction_context(c, cmd == Cmd::Weave)?);
        }
        ensure!(self.draft_plan == key, "规划或章节已变动，请重新生成");
        Ok(())
    }
    pub fn receive_directions(&mut self, cx: &mut Context<Self>) -> Result<String> {
        ensure!(self.flush(cx), "请先保存");
        self.check_draft()?;
        let (b, c) = self.lib.pos();
        let ch = self.lib.current();
        ensure!(
            self.src
                .as_ref()
                .is_some_and(|src| src.chapter == ch.id && src.text == ch.markdown),
            "本章已变动，请重新生成走向"
        );
        let options = studio::parse_directions(&self.draft)?;
        let n = options.len();
        self.lib.books[b].chapters[c].notes.options = options;
        self.changed(cx);
        Ok(format!("已生成 {n} 条下一章走向，可多选"))
    }
    pub fn reload_notes(&self, w: &mut Window, cx: &mut Context<Self>) {
        let (b, c) = self.lib.pos();
        self.notes.update(cx, |f, cx| {
            f.set_value(self.document.text(&self.lib.books[b], c).to_owned(), w, cx)
        });
    }
    pub fn open_document(&mut self, t: Job, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.flush(cx), "请先保存创作资料");
        let (b, c) = self.lib.pos();
        self.lib.books[b].check_job(c, t)?;
        self.document = t;
        self.reload_notes(w, cx);
        self.mode = Mode::Studio;
        Ok(())
    }
    pub fn accept_document(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.stop.is_none() && self.flush(cx), "请先停止生成并保存");
        let t = self.target;
        self.check_draft()?;
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let src = self
            .src
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("请先生成候选稿"))?;
        let output = src.apply(&book.chapters[c], &self.draft, false)?;
        ensure!(
            self.original == t.text(book, c),
            "原资料已修改，请核对后复制候选稿"
        );
        if self.branch == Some(Cmd::Weave) {
            let old = book.chapters.get(c + 1);
            studio::parse_next(&output)?;
            if old.is_some_and(|ch| !ch.notes.plan.is_empty())
                && !confirm("用合并后的蓝图更新下一章？原蓝图会保存到历史版本。")
            {
                return Ok(());
            }
            let mut next = self.lib.clone();
            next.books[b].adopt_next(c, &output)?;
            next.selected = next.books[b].chapters[c + 1].id.clone();
            let before: Vec<_> = old.iter().map(|ch| ch.id.as_str()).collect();
            self.db.commit(
                &next,
                &self.prefs,
                old.is_none(),
                &before,
                "合并下一章走向前",
            )?;
            self.lib = next;
            self.refresh(w, cx);
            self.resume_stage(w, cx);
        } else if self.batch {
            let mut next = self.lib.clone();
            let start = next.books[b].append_blueprints(&output)?;
            next.selected = next.books[b].chapters[start].id.clone();
            self.db.save(&next, &self.prefs, true)?;
            self.lib = next;
            self.refresh(w, cx);
            self.resume_stage(w, cx);
        } else if t == Job::Cast {
            let cards = studio::parse_cards(&output, &book.cards)?;
            self.card = book.cards.len();
            self.lib.books[b].cards.extend(cards);
            self.lib.books[b].story.approval.clear();
            self.lib.books[b].clear_options();
            self.show_card(w, cx);
            self.mode = Mode::Cards;
            self.changed(cx);
        } else {
            ensure!(Job::DOCUMENTS.contains(&t), "请使用正确的采纳入口");
            if matches!(t, Job::Outline | Job::Plan) {
                studio::check_length(&output)?;
            }
            if !self.original.is_empty() && !confirm(&format!("用候选稿替换已有的{}？", t.label()))
            {
                return Ok(());
            }
            if matches!(t, Job::Plan | Job::Review) {
                let mut next = book.chapters[c].clone();
                if t == Job::Plan {
                    next.notes.plan = output;
                    next.notes.approved_for.clear();
                    next.notes.options.clear();
                } else {
                    next.notes.review = output;
                }
                self.save_versioned(next, "更新章节笔记前")?;
            } else {
                t.set_document(&mut self.lib.books[b], c, output);
                self.changed(cx);
            }
            self.document = t;
            self.reload_notes(w, cx);
            self.mode = Mode::Studio;
        }
        self.clear_draft();
        self.prompt.update(cx, |s, cx| s.set_value("", w, cx));
        self.status = format!("已采纳 · {}", t.label());
        Ok(())
    }
    pub fn change_profile(
        &mut self,
        cmd: Cmd,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(self.stop.is_none(), "请先停止模型请求");
        ensure!(self.flush(cx), "请先保存");
        let mut next = self.prefs.clone();
        next.active.session_key = self.key.read(cx).value().to_string();
        match cmd {
            Cmd::Profile(i) => next.switch(i),
            Cmd::AddProfile => next.duplicate(),
            Cmd::RemoveProfile => {
                ensure!(!next.profiles.is_empty(), "请至少保留一项配置");
                if !confirm(&format!(
                    "删除配置「{}」？关联任务将跟随当前配置，接下来使用「{}」。",
                    next.active.name, next.profiles[0].name
                )) {
                    return Ok(());
                }
                next.routes.retain(|_, id| *id != next.active.id);
                next.active = next.profiles.remove(0)
            }
            _ => unreachable!(),
        }
        self.db.save(&self.lib, &next, false)?;
        self.prefs = next;
        let p = &self.prefs.active;
        for (f, v) in [
            (&self.profile, &p.name),
            (&self.url, &p.url),
            (&self.model, &p.model),
            (&self.tokens, &p.tokens),
            (&self.seconds, &p.seconds),
            (&self.key, &p.session_key),
        ] {
            f.update(cx, |s, cx| s.set_value(v.clone(), w, cx))
        }
        self.models.clear();
        self.status = format!("当前配置 · {}", p.name);
        Ok(())
    }
    pub fn show_card(&self, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.lib.pos().0;
        let blank = store::Card::default();
        let c = self.lib.books[b].cards.get(self.card).unwrap_or(&blank);
        for (f, v) in self.card_fields.iter().zip([
            &c.name,
            &c.identity,
            &c.personality,
            &c.relationships,
            &c.status,
        ]) {
            f.update(cx, |s, cx| s.set_value(v.clone(), w, cx))
        }
    }
    pub fn change_card(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.flush(cx), "请先保存人物卡");
        let b = self.lib.pos().0;
        let cards = &mut self.lib.books[b].cards;
        match cmd {
            Cmd::Card(i) => self.card = i,
            Cmd::AddCard => {
                self.card = cards.len();
                cards.push(store::Card::default());
                self.changed(cx)
            }
            Cmd::RemoveCard => {
                if !confirm("删除当前人物卡？正文和摘要不会改动。 ") {
                    return Ok(());
                }
                cards.remove(self.card);
                self.lib.books[b].story.approval.clear();
                self.lib.books[b].clear_options();
                self.card = self.card.saturating_sub(1);
                self.changed(cx)
            }
            _ => unreachable!(),
        }
        self.show_card(w, cx);
        Ok(())
    }
    pub fn load_history(&mut self, cx: &App) -> Result<()> {
        ensure!(self.flush(cx), "请先保存");
        self.history = self.db.history(&self.lib.selected)?;
        self.version = 0;
        self.mode = Mode::History;
        Ok(())
    }
    // The editor is updated only after the database transaction succeeds.
    fn save_versioned(&mut self, next: Chapter, reason: &str) -> Result<()> {
        ensure!(next.id == self.lib.selected, "请回到原章节");
        let (b, c) = self.lib.pos();
        let old = std::mem::replace(&mut self.lib.books[b].chapters[c], next);
        if let Err(e) = self
            .db
            .commit(&self.lib, &self.prefs, false, &[&old.id], reason)
        {
            self.lib.books[b].chapters[c] = old;
            return Err(e);
        }
        Ok(())
    }
    pub fn restore(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.flush(cx), "请先保存");
        let (b, c) = self.lib.pos();
        self.lib.books[b].check_job(c, Job::Prose)?;
        let v = &self.history[self.version];
        if !confirm(&format!(
            "恢复 {} 的标题、正文、摘要、细纲、审稿意见和定稿状态？当前稿会先保存到历史版本。",
            v.date
        )) {
            return Ok(());
        }
        self.save_versioned(v.chapter.clone(), "恢复前")?;
        self.refresh(w, cx);
        self.status = "已恢复版本，原稿仍在历史中".into();
        Ok(())
    }
    pub fn replace_all(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(self.flush(cx), "请先保存");
        let b = self.lib.pos().0;
        let book = &self.lib.books[b];
        let from = self.find.read(cx).value();
        let to = self.replacement.read(cx).value();
        ensure!(
            !from.is_empty() && from != to,
            "请输入查找内容和不同的替换文字"
        );
        let hits = book.matches(&from);
        ensure!(
            hits.iter().all(|(i, _)| book.writable(*i)),
            "部分匹配章节尚未确认蓝图"
        );
        let total: usize = hits.iter().map(|(_, n)| n).sum();
        ensure!(total > 0, "当前作品中没有匹配项");
        let action = if to.is_empty() {
            format!("删除「{from}」")
        } else {
            format!("将「{from}」替换为「{to}」")
        };
        if !confirm(&format!(
            "在《{}》的 {} 章正文中{}，共 {} 处？每章会保留修改前的版本。",
            book.title,
            hits.len(),
            action,
            total
        )) {
            return Ok(());
        }
        let mut next = self.lib.clone();
        let ids = next.books[b].replace(&from, &to);
        let before = ids.iter().map(String::as_str).collect::<Vec<_>>();
        self.db
            .commit(&next, &self.prefs, true, &before, "全书替换前")?;
        self.lib = next;
        self.refresh(w, cx);
        self.status = format!("已修改 {} 章，共 {} 处", ids.len(), total);
        Ok(())
    }
    pub fn clear_draft(&mut self) {
        self.batch = false;
        self.branch = None;
        self.full_chapter = false;
        self.draft_plan.clear();
        self.draft.clear();
        self.src = None;
        self.original.clear();
        self.target = Job::Prose;
        self.draft_model.clear();
        self.context.clear()
    }
    pub fn accept_summary(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.stop.is_none() && self.flush(cx),
            "请先停止生成并保存正文"
        );
        self.check_draft()?;
        let mut ch = self.lib.current().clone();
        ensure!(
            self.target == Job::Summary && self.original == ch.summary,
            "摘要已修改或章节已切换，请核对后复制候选稿"
        );
        let src = self
            .src
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("请先生成摘要"))?;
        ch.set_summary(src.apply(&ch, &self.draft, false)?);
        self.save_versioned(ch, "更新摘要前")?;
        self.summary.update(cx, |s, cx| {
            s.set_value(self.lib.current().summary.clone(), w, cx)
        });
        self.clear_draft();
        self.mode = Mode::Summary;
        self.preview_memory(cx);
        self.status = "摘要已保存到本章".into();
        Ok(())
    }
    pub fn apply(&mut self, append: bool, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.stop.is_none() && matches!(self.target, Job::Prose | Job::Polish),
            "请先停止正文生成"
        );
        ensure!(self.flush(cx), "请先保存");
        if let Some(src) = &self.src {
            self.check_draft()?;
            let mut ch = self.lib.current().clone();
            let text = src.apply(&ch, &self.draft, append)?;
            if !append
                && src.range.is_empty()
                && !src.text.is_empty()
                && !confirm("用候选稿替换本章全文？当前稿会保存到历史版本。")
            {
                return Ok(());
            }
            ch.edit(text.clone());
            self.save_versioned(
                ch,
                if append {
                    "AI 追加前"
                } else {
                    "AI 替换前"
                },
            )?;
            self.body.update(cx, |s, cx| {
                s.replace_all(text, w, cx);
                s.focus(w, cx)
            });
            self.reload_notes(w, cx);
            let suggest =
                self.full_chapter && !self.prefs.suggestions_off && !self.prefs.memory_off;
            self.clear_draft();
            self.prompt.update(cx, |s, cx| s.set_value("", w, cx));
            self.status = "已写入，原稿可在历史中恢复".into();
            let (b, c) = self.lib.pos();
            if suggest && self.lib.books[b].check_next(c).is_ok() {
                if let Err(e) = self.run(Cmd::Suggest, w, cx) {
                    self.status = format!("正文已保存，走向未生成：{e}");
                }
            }
        }
        Ok(())
    }
}
