use super::*;
use gpui_kit::component::input::{Input, Textarea};
use pulldown_cmark::{Event as Md, Options, Parser, Tag, TagEnd};
const INK: u32 = 0x26322f;
const MUTED: u32 = 0x616c67;
const PAPER: u32 = 0xfffefa;
const SIDE: u32 = 0xf6f6f0;
const LINE: u32 = 0xe3e5db;
const RED: u32 = 0xa43827;
const ROSE: u32 = 0xf7e7df;
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}
fn label(t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .child(t.into())
}
fn heading(s: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(16.))
        .child(s.into())
}
fn btn(text: impl Into<SharedString>, cmd: Cmd, style: u8, cx: &Context<Desk>) -> Stateful<Div> {
    let text = text.into();
    let id: SharedString = match cmd {
        Cmd::Open(b, c) => format!("chapter-{b}-{c}-{style}").into(),
        Cmd::Card(i) => format!("card{i}").into(),
        Cmd::Profile(i) => format!("profile{i}").into(),
        Cmd::Inspect(i) => format!("version{i}").into(),
        Cmd::Pick(i) => format!("model{i}").into(),
        Cmd::Skill(i) => format!("skill{i}").into(),
        Cmd::Assign(t) => format!("assign-{t:?}").into(),
        Cmd::Document(t) => format!("document-{t:?}").into(),
        Cmd::ToggleDirection(i) => format!("option-{i}").into(),
        _ => text.clone(),
    };
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .tab_index(0)
        .cursor_pointer()
        .rounded_md()
        .px_2()
        .py_1()
        .min_h(px(31.))
        .justify_center()
        .text_size(px(14.))
        .text_color(rgb(match style {
            1 => RED,
            2 => 0xffffff,
            _ => INK,
        }))
        .when(style > 0, |el| {
            el.bg(rgb(if style == 2 { RED } else { ROSE }))
        })
        .hover(move |s| s.bg(rgb(if style == 2 { 0x8c3020 } else { 0xe9eae1 })))
        .focus(|s| s.border_1().border_color(rgb(RED)))
        .on_click(cx.listener(move |s, _, w, cx| s.dispatch(cmd, w, cx)))
        .child(div().min_w_0().truncate().child(text))
}
fn markdown(raw: &str) -> Div {
    let mut out = col().gap_3().text_size(px(17.)).line_height(px(31.));
    let mut line = String::new();
    let mut title = false;
    let mut quote = false;
    let mut bold = None;
    let mut hi = vec![];
    for e in Parser::new_ext(
        raw,
        Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
    ) {
        match e {
            Md::Start(Tag::Heading { .. }) => title = true,
            Md::Start(Tag::BlockQuote(_)) => quote = true,
            Md::End(TagEnd::BlockQuote(_)) => quote = false,
            Md::Start(Tag::Strong) => bold = Some(line.len()),
            Md::End(TagEnd::Strong) => {
                if let Some(i) = bold.take() {
                    hi.push((
                        i..line.len(),
                        HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    ))
                }
            }
            Md::Start(Tag::Item) => line.push_str("•  "),
            Md::TaskListMarker(v) => line.push_str(if v { "☑ " } else { "☐ " }),
            Md::End(TagEnd::TableCell) => line.push_str("     "),
            Md::Rule => out = out.child(div().h(px(1.)).bg(rgb(LINE))),
            Md::Text(t) | Md::Code(t) | Md::Html(t) | Md::InlineHtml(t) => line.push_str(&t),
            Md::SoftBreak | Md::HardBreak => line.push('\n'),
            Md::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::TableRow
                | TagEnd::HtmlBlock,
            ) => {
                if !line.is_empty() {
                    out = out.child(
                        div()
                            .when(title, |el| {
                                el.font_weight(FontWeight::BOLD).text_size(px(22.))
                            })
                            .when(quote, |el| {
                                el.border_l_2()
                                    .border_color(rgb(RED))
                                    .pl_3()
                                    .text_color(rgb(MUTED))
                            })
                            .child(
                                StyledText::new(std::mem::take(&mut line))
                                    .with_highlights(std::mem::take(&mut hi)),
                            ),
                    )
                }
                title = false
            }
            _ => (),
        }
    }
    out.child(line)
}
impl Desk {
    fn next_job(&self) -> Job {
        if self.src.is_some() && !matches!(self.target, Job::Prose | Job::Polish) {
            self.target
        } else {
            Job::for_skill(self.skill)
        }
    }
    fn next_command(&self) -> Cmd {
        if let Some(branch) = self.branch {
            return branch;
        }
        if self.batch {
            return Cmd::Batch;
        }
        if self.src.is_some() && !matches!(self.target, Job::Prose | Job::Polish) {
            Cmd::Generate(self.target)
        } else {
            Cmd::Run
        }
    }
    fn model_badge(&self, t: Job, cx: &Context<Self>) -> Div {
        let name = match self.prefs.assigned(t) {
            Ok(p) if p.id == self.prefs.active.id => format!(
                "{} · {}",
                self.profile.read(cx).value(),
                self.model.read(cx).value()
            ),
            Ok(p) => format!("{} · {}", p.name, p.model),
            Err(e) => e.to_string(),
        };
        label(format!("{}  /  {}", t.label(), name)).truncate()
    }
    fn team_panel(&self, cx: &Context<Self>) -> Div {
        let mut panel = col()
            .gap_2()
            .child(row().justify_between().child(heading("AI 分工")).child(btn(
                "模型设置",
                Cmd::Mode(Mode::Config),
                1,
                cx,
            )))
            .child(label(format!("当前配置 · {}", self.profile.read(cx).value())).truncate());
        for (i, p) in self.prefs.profiles.iter().enumerate() {
            panel = panel.child(
                btn(
                    format!("切换至 {} · {}", p.name, p.model),
                    Cmd::Profile(i),
                    0,
                    cx,
                )
                .justify_start(),
            );
        }
        for t in Job::ALL {
            let linked = self.prefs.routes.get(&t);
            let assigned = linked == Some(&self.prefs.active.id);
            let name = match linked {
                None => "跟随当前".to_owned(),
                _ => self
                    .prefs
                    .assigned(t)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|_| "配置不存在".into()),
            };
            panel = panel.child(
                row()
                    .justify_between()
                    .pt_1()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(
                        col()
                            .flex_1()
                            .child(t.label())
                            .child(label(name).truncate()),
                    )
                    .child(btn(
                        if assigned {
                            "取消指定"
                        } else {
                            "指定当前"
                        },
                        Cmd::Assign(t),
                        u8::from(assigned),
                        cx,
                    )),
            );
        }
        panel.child(btn("返回写作", Cmd::Mode(Mode::Ai), 0, cx))
    }
    fn finalize_button(&self, cx: &Context<Self>) -> Stateful<Div> {
        let done = self.lib.current().notes.finalized;
        btn(
            if done {
                "已定稿 · 取消定稿"
            } else {
                "标记本章定稿"
            },
            Cmd::Finalize,
            u8::from(done),
            cx,
        )
    }
    fn planning_board(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let planned = book.planned();
        let missing = book.missing();
        let mut panel = col()
            .gap_3()
            .p_5()
            .child(
                row()
                    .flex_wrap()
                    .child(
                        heading(if planned {
                            "02   章节蓝图"
                        } else {
                            "01   全书规划"
                        })
                        .text_color(rgb(RED)),
                    )
                    .child(label(if planned {
                        " /  03   正文写作"
                    } else {
                        " /  02   章节蓝图   /   03   正文写作"
                    })),
            )
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .child(heading(self.book.read(cx).value().to_string()).text_size(px(23.)))
                    .child(label(format!("规划已完成 {} / 4", 4 - missing.len()))),
            );
        panel = panel.child(
            row().child(label("目标篇幅（万字）")).child(
                div()
                    .flex_1()
                    .child(Input::new(&self.length_goal).aria_label("目标篇幅（万字）")),
            ),
        );
        if !planned {
            if missing.is_empty() {
                panel = panel.child(btn("确认全书规划，进入章节蓝图", Cmd::ConfirmStory, 2, cx));
            } else {
                panel = panel.child(
                    label(format!(
                        "缺少{}，正文未解锁",
                        missing
                            .iter()
                            .map(|t| t.label())
                            .collect::<Vec<_>>()
                            .join("、")
                    ))
                    .text_color(rgb(RED)),
                );
            }
        } else {
            panel = panel
                .child(
                    row()
                        .flex_wrap()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .pt_3()
                        .child(btn("本章蓝图", Cmd::Document(Job::Plan), 1, cx))
                        .child(btn("AI 批量拆章", Cmd::Batch, 1, cx)),
                )
                .child(Input::new(&self.title).aria_label("章节标题"))
                .child(label(book.chapters[c].notes.plan.clone()).line_height(px(23.)))
                .when(!book.chapters[c].notes.route.is_empty(), |el| {
                    el.child(label(book.chapters[c].notes.route.clone()).line_height(px(22.)))
                })
                .child(btn("确认本章蓝图，开始写作", Cmd::ConfirmPlan, 2, cx));
        }
        for t in [
            Job::Brief,
            Job::World,
            Job::Cast,
            Job::Outline,
            Job::Timeline,
            Job::Core,
            Job::Threads,
        ] {
            let selected = if t == Job::Cast {
                self.mode == Mode::Cards
            } else {
                self.mode == Mode::Studio && self.document == t
            };
            let summary = if t == Job::Cast {
                book.cards
                    .iter()
                    .filter(|v| !v.name.trim().is_empty())
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>()
                    .join("、")
            } else if t == Job::Timeline || t == Job::World {
                t.text(book, c).trim().to_owned()
            } else {
                studio::clip(t.text(book, c).trim(), 75)
            };
            let cmd = if t == Job::Cast {
                Cmd::Mode(Mode::Cards)
            } else {
                Cmd::Document(t)
            };
            panel = panel.child(
                col()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .pt_2()
                    .child(
                        row()
                            .justify_between()
                            .child(btn(t.label(), cmd, u8::from(selected), cx))
                            .child(label(
                                if matches!(t, Job::Timeline | Job::Core | Job::Threads)
                                    && summary.is_empty()
                                {
                                    "选填"
                                } else if missing.contains(&t) {
                                    "待补充"
                                } else {
                                    "已填写"
                                },
                            )),
                    )
                    .when(!summary.is_empty(), |el| {
                        el.child(label(summary).px_2().line_height(px(21.)))
                    }),
            );
        }
        panel.child(
            row()
                .flex_wrap()
                .child(btn("模型设置", Cmd::Mode(Mode::Config), 0, cx))
                .when(!book.chapters[c].markdown.is_empty(), |el| {
                    el.child(btn("只读预览", Cmd::Mode(Mode::Read), 0, cx))
                })
                .when(self.src.is_some(), |el| {
                    el.child(btn("查看候选稿", Cmd::Mode(Mode::Ai), 1, cx))
                }),
        )
    }
    fn studio_panel(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let done = book.chapters.iter().filter(|ch| ch.notes.finalized).count();
        let mut tabs = row().flex_wrap().gap_1();
        for t in Job::DOCUMENTS {
            if book.check_job(c, t).is_err() {
                continue;
            }
            let mark = if t.text(book, c).trim().is_empty() {
                ""
            } else {
                " ✓"
            };
            tabs = tabs.child(btn(
                format!("{}{mark}", t.label()),
                Cmd::Document(t),
                u8::from(t == self.document),
                cx,
            ));
        }
        let t = self.document;
        if book.check_job(c, t).is_err() {
            return col().child(btn("返回全书规划", Cmd::Document(Job::Brief), 1, cx));
        }
        col()
            .gap_2()
            .child(
                row()
                    .justify_between()
                    .child(heading("创作资料"))
                    .child(btn("AI 分工", Cmd::Mode(Mode::Team), 0, cx)),
            )
            .child(label(if book.planned() {
                format!("全书 {} 章 · 已定稿 {done} 章", book.chapters.len())
            } else {
                format!("全书规划 · {} / 4", 4 - book.missing().len())
            }))
            .child(tabs.child(btn(
                format!("人物 {}", book.cards.len()),
                Cmd::Mode(Mode::Cards),
                0,
                cx,
            )))
            .child(heading(t.label()))
            .when(book.writable(c) && t == Job::Brief, |el| {
                el.child(
                    row().child(label("目标篇幅（万字）")).child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.length_goal).aria_label("目标篇幅（万字）")),
                    ),
                )
            })
            .when(matches!(t, Job::Plan | Job::Outline), |el| {
                el.child(label("AI 目标 100～300 字，最多 500 字"))
            })
            .child(Textarea::new(&self.notes).aria_label(t.label()).h(px(
                if matches!(t, Job::Timeline | Job::Plan | Job::World) {
                    300.
                } else {
                    192.
                },
            )))
            .child(self.model_badge(t, cx))
            .child(
                Textarea::new(&self.prompt)
                    .aria_label("创作要求")
                    .h(px(78.)),
            )
            .child(if self.stop.is_some() {
                btn("停止生成", Cmd::Stop, 2, cx)
            } else {
                btn(format!("AI 生成{}", t.label()), Cmd::Generate(t), 2, cx)
            })
            .when(t == Job::Plan, |el| {
                el.child(btn("AI 批量拆章", Cmd::Batch, 1, cx))
            })
            .when(book.writable(c), |el| {
                el.child(
                    row()
                        .flex_wrap()
                        .child(btn("写本章", Cmd::Generate(Job::Prose), 1, cx))
                        .child(btn("摘要", Cmd::Mode(Mode::Summary), 0, cx))
                        .child(self.finalize_button(cx)),
                )
            })
    }
    fn sidebar(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let filter = self.search.read(cx).value();
        let mut list = col().id("shelf").overflow_y_scroll().flex_1().gap_1();
        for (i, v) in self.lib.books.iter().enumerate() {
            if i != b {
                list = list.child(
                    btn(format!("《{}》", v.title), Cmd::Open(i, 0), 0, cx)
                        .justify_start()
                        .flex_shrink_0(),
                )
            }
        }
        list = list.child(
            row()
                .mt_2()
                .justify_between()
                .child(heading(if book.planned() {
                    "章节目录"
                } else {
                    "已有章节"
                }))
                .when(book.planned(), |el| {
                    el.child(btn("＋ 新章", Cmd::NewChapter, 0, cx))
                }),
        );
        for (i, v) in book.chapters.iter().enumerate() {
            if !book.planned() && v.markdown.is_empty() && v.notes.plan.is_empty() {
                continue;
            }
            if !v.title.contains(filter.as_ref()) && !v.markdown.contains(filter.as_ref()) {
                continue;
            }
            list = list.child(
                btn(
                    format!(
                        "{:02} {} {}",
                        i + 1,
                        if v.notes.finalized { "✓" } else { "  " },
                        if v.title.is_empty() {
                            "未命名章节"
                        } else {
                            &v.title
                        }
                    ),
                    Cmd::Open(b, i),
                    u8::from(c == i),
                    cx,
                )
                .h(px(40.))
                .flex_shrink_0()
                .justify_start(),
            )
        }
        col()
            .w(px(226.))
            .flex_shrink_0()
            .bg(rgb(SIDE))
            .p_3()
            .gap_3()
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .justify_between()
                    .child(label(format!("书架  /  {} 部", self.lib.books.len())))
                    .child(btn("＋ 新作品", Cmd::NewBook, 0, cx)),
            )
            .child(
                Input::new(&self.book)
                    .aria_label("书名")
                    .appearance(false)
                    .text_size(px(19.))
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                Input::new(&self.search)
                    .aria_label("搜索章节")
                    .cleanable(true),
            )
            .child(
                row()
                    .justify_between()
                    .child(btn(
                        "创作资料",
                        Cmd::Mode(Mode::Studio),
                        u8::from(self.mode == Mode::Studio),
                        cx,
                    ))
                    .child(btn(
                        "AI 分工",
                        Cmd::Mode(Mode::Team),
                        u8::from(self.mode == Mode::Team),
                        cx,
                    )),
            )
            .child(list)
            .child(
                row()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .pt_2()
                    .justify_between()
                    .child(btn("删除本章", Cmd::Delete(false), 0, cx))
                    .child(btn("删除作品", Cmd::Delete(true), 0, cx)),
            )
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        let mut items = col().gap_2().child(
            row()
                .justify_between()
                .child(heading("模型配置"))
                .child(btn("＋ 新配置", Cmd::AddProfile, 1, cx)),
        );
        if !self.prefs.profiles.is_empty() {
            items = items.child(label("切换配置"));
            for (i, p) in self.prefs.profiles.iter().enumerate() {
                items = items.child(
                    btn(format!("{} · {}", p.name, p.model), Cmd::Profile(i), 0, cx)
                        .justify_start(),
                )
            }
        }
        items = items
            .child(label("当前配置名称"))
            .child(Input::new(&self.profile).aria_label("当前配置名称"))
            .child(label("服务地址 · 本机端口或 HTTPS 接口根地址"))
            .child(Input::new(&self.url).aria_label("服务地址"))
            .child(label("使用远程模型时，生成所需的稿件与资料会发往该服务。"))
            .child(label("API Key · 按配置隔离，退出后清除"))
            .child(Input::new(&self.key).aria_label("API Key").mask_toggle())
            .child(label("模型 ID"))
            .child(Input::new(&self.model).aria_label("模型 ID"))
            .child(
                row()
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(label("最大输出 tokens"))
                            .child(Input::new(&self.tokens).aria_label("输出上限")),
                    )
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(label("空闲超时（秒）"))
                            .child(Input::new(&self.seconds).aria_label("空闲超时")),
                    ),
            )
            .child(btn(
                if self.prefs.active.no_thinking {
                    "已禁用思考 · 点击恢复默认"
                } else {
                    "使用模型默认值 · 点击禁用思考"
                },
                Cmd::Thinking,
                1,
                cx,
            ))
            .child(label("服务不支持 thinking 参数时，请使用模型默认值。"))
            .child(
                row()
                    .child(if self.stop.is_none() {
                        btn("读取模型", Cmd::Models, 2, cx)
                    } else {
                        btn("停止", Cmd::Stop, 2, cx)
                    })
                    .child(btn("AI 分工", Cmd::Mode(Mode::Team), 1, cx))
                    .child(btn("返回写作", Cmd::Mode(Mode::Ai), 0, cx)),
            );
        if !self.prefs.profiles.is_empty() {
            items = items.child(btn("删除当前配置", Cmd::RemoveProfile, 0, cx))
        }
        for (i, item) in self.models.iter().enumerate() {
            items = items.child(
                btn(
                    item.clone(),
                    Cmd::Pick(i),
                    u8::from(*item == self.prefs.active.model),
                    cx,
                )
                .justify_start()
                .flex_shrink_0(),
            )
        }
        items
    }
    fn directions(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let notes = &book.chapters[c].notes;
        let picked = notes.options.iter().filter(|o| o.selected).count();
        let mut panel = col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(heading(format!("第 {} 章走向", c + 2)))
                    .child(btn("返回写作", Cmd::Mode(Mode::Ai), 0, cx)),
            )
            .child(self.model_badge(Job::Plan, cx))
            .child(
                btn(
                    if self.prefs.suggestions_off {
                        "□ 采纳整章后自动推荐"
                    } else {
                        "✓ 采纳整章后自动推荐"
                    },
                    Cmd::AutoSuggest,
                    u8::from(!self.prefs.suggestions_off),
                    cx,
                )
                .justify_start(),
            )
            .child(label("时事素材 · 选填"))
            .child(
                Textarea::new(&self.events)
                    .aria_label("时事素材")
                    .h(px(80.)),
            );
        if let Err(e) = book.check_next(c) {
            return panel.child(label(e.to_string()));
        }
        if self.prefs.memory_off {
            return panel.child(btn("开启长期记忆", Cmd::Memory, 1, cx));
        }
        if self.stop.is_some() {
            return panel
                .child(label("正在构思…"))
                .child(btn("停止生成", Cmd::Stop, 1, cx));
        }
        if notes.options.is_empty() {
            return panel.child(btn("生成 3～5 条走向", Cmd::Suggest, 2, cx));
        }
        panel = panel.child(
            row()
                .justify_between()
                .child(label(format!("可多选 · 已选 {picked} 条")))
                .child(btn("换一组", Cmd::Suggest, 1, cx)),
        );
        for (i, option) in notes.options.iter().enumerate() {
            let marker = if option.selected { "✓" } else { "□" };
            panel = panel.child(
                col()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .pt_2()
                    .child(
                        btn(
                            format!("{marker}  {}", option.title),
                            Cmd::ToggleDirection(i),
                            u8::from(option.selected),
                            cx,
                        )
                        .justify_start(),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(23.))
                            .child(option.plot.clone()),
                    )
                    .child(label(format!("依据 · {}", option.anchor)).line_height(px(20.))),
            );
        }
        panel.when(picked > 0, |el| {
            el.child(btn("合并为下一章蓝图", Cmd::Weave, 2, cx))
        })
    }
    fn writer(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let writable = self.lib.books[b].writable(c);
        if !writable && self.src.is_none() {
            return col().child(btn("返回规划", Cmd::Mode(Mode::Studio), 1, cx));
        }
        let mut skills = row().flex_wrap().gap_1();
        for (i, name) in SKILLS
            .iter()
            .map(|s| s.0)
            .chain(self.prefs.skills.iter().map(|s| s.name.as_str()))
            .enumerate()
        {
            skills = skills.child(
                btn(
                    name.to_owned(),
                    Cmd::Skill(i),
                    u8::from(self.skill == i),
                    cx,
                )
                .min_w(px(61.))
                .max_w(px(255.)),
            )
        }
        let mut panel = col()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(heading(if self.branch == Some(Cmd::Weave) {
                        "下一章蓝图"
                    } else if self.batch {
                        "批量拆章"
                    } else if writable {
                        "AI 写作"
                    } else {
                        "AI 规划"
                    }))
                    .child(btn("模型设置", Cmd::Mode(Mode::Config), 0, cx)),
            )
            .child(self.model_badge(self.next_job(), cx))
            .child(
                row()
                    .flex_wrap()
                    .child(btn("创作资料", Cmd::Mode(Mode::Studio), 1, cx))
                    .when(writable, |el| {
                        el.child(btn("下一章走向", Cmd::Mode(Mode::Directions), 1, cx))
                    })
                    .child(btn("AI 分工", Cmd::Mode(Mode::Team), 0, cx)),
            )
            .when(writable && self.branch.is_none(), |el| {
                el.child(row().justify_between().child(label("写作技能")).child(btn(
                    "＋ 加载 Skill",
                    Cmd::LoadSkill,
                    0,
                    cx,
                )))
                .child(skills)
                .child(
                    label(self.skill().1.chars().take(100).collect::<String>())
                        .line_height(px(22.)),
                )
                .when(self.skill >= SKILLS.len(), |el| {
                    el.child(btn("移除技能", Cmd::RemoveSkill, 0, cx))
                })
            })
            .when(self.branch.is_none(), |el| {
                el.child(heading("本次要求")).child(
                    Textarea::new(&self.prompt)
                        .aria_label("写作要求")
                        .h(px(96.)),
                )
            })
            .child(
                btn(
                    if self.prefs.memory_off {
                        "长期记忆已关闭"
                    } else {
                        "长期记忆已开启"
                    },
                    Cmd::Memory,
                    u8::from(!self.prefs.memory_off),
                    cx,
                )
                .justify_start(),
            )
            .when(writable && self.branch.is_none(), |el| {
                el.child(
                    btn(
                        if self.previous {
                            "已参考上章结尾"
                        } else {
                            "参考上章结尾"
                        },
                        Cmd::Prev,
                        u8::from(self.previous),
                        cx,
                    )
                    .justify_start(),
                )
            })
            .child(
                if self.stop.is_some() {
                    btn("停止生成", Cmd::Stop, 2, cx)
                } else {
                    btn(
                        format!(
                            "{} · {}",
                            if self.draft.is_empty() {
                                "开始生成"
                            } else {
                                "重新生成"
                            },
                            self.next_job().label()
                        ),
                        self.next_command(),
                        2,
                        cx,
                    )
                }
                .h(px(40.))
                .flex_shrink_0(),
            );
        if !self.draft.is_empty() && self.branch != Some(Cmd::Suggest) {
            let summary = self.target == Job::Summary;
            panel = panel
                .child(
                    row()
                        .justify_between()
                        .child(heading(format!("{}候选稿", self.target.label())))
                        .child(btn("复制", Cmd::Copy, 0, cx)),
                )
                .child(label(self.draft_model.clone()).truncate());
            if let Some(src) = &self.src {
                if src.chapter != self.lib.selected {
                    panel = panel.child(
                        label("当前已切换章节。请回到生成时的章节再采纳。").text_color(rgb(RED)),
                    )
                }
            }
            if self.stop.is_none() {
                let actions = if summary {
                    row().child(btn("采纳为本章摘要", Cmd::AcceptSummary, 1, cx))
                } else if !matches!(self.target, Job::Prose | Job::Polish) {
                    row().child(btn(
                        if self.branch == Some(Cmd::Weave) {
                            "采纳下一章蓝图".into()
                        } else if self.batch {
                            "采纳章节蓝图".into()
                        } else if self.target == Job::Cast {
                            "新增人物卡".into()
                        } else {
                            format!("采纳到{}", self.target.label())
                        },
                        Cmd::AcceptDocument,
                        1,
                        cx,
                    ))
                } else {
                    row().child(btn("追加", Cmd::Apply(true), 1, cx)).child(btn(
                        if self.src.as_ref().is_some_and(|s| !s.range.is_empty()) {
                            "替换选段"
                        } else {
                            "替换本章"
                        },
                        Cmd::Apply(false),
                        1,
                        cx,
                    ))
                };
                panel = panel.child(actions.flex_wrap().child(btn("舍弃", Cmd::Discard, 0, cx)))
            }
            let preview = if self.batch || self.branch == Some(Cmd::Weave) {
                studio::parse_blueprints(&self.draft)
                    .map(|rows| {
                        rows.iter()
                            .map(|item| format!("{}\n{}", item.title, item.plan))
                            .collect::<Vec<_>>()
                            .join("\n\n")
                    })
                    .unwrap_or_else(|_| self.draft.clone())
            } else if self.target == Job::Cast {
                studio::parse_cards(&self.draft, &[])
                    .map(|cards| {
                        cards
                            .iter()
                            .map(memory::card_text)
                            .collect::<Vec<_>>()
                            .join("\n\n")
                    })
                    .unwrap_or_else(|_| self.draft.clone())
            } else {
                self.draft.clone()
            };
            panel = panel.child(div().line_height(px(26.)).child(preview))
        }
        if !self.context.is_empty() {
            panel = panel
                .child(heading("本次参考的记忆"))
                .child(label(self.context.clone()).line_height(px(23.)))
        }
        panel
    }
}
impl Render for Desk {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = w.viewport_size().width < px(1030.);
        let show_side = !self.fold;
        let (bi, ci) = self.lib.pos();
        let locked = !self.lib.books[bi].writable(ci);
        let show_tools = !matches!(self.mode, Mode::Write | Mode::Split | Mode::Read)
            || locked && self.mode != Mode::Read;
        let raw = self.body.read(cx).value();
        let count = raw.chars().filter(|c| !c.is_whitespace()).count();
        let sel = self.body.read(cx).selected_range();
        let selected = raw.get(sel).unwrap_or("").chars().count();
        let (b, c) = self.lib.pos();
        let top = row()
            .h(px(58.))
            .flex_shrink_0()
            .px_4()
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .rounded_md()
                    .bg(rgb(RED))
                    .text_color(rgb(PAPER))
                    .px_2()
                    .py_1()
                    .font_weight(FontWeight::BOLD)
                    .child("墨"),
            )
            .child(heading("墨案  InkCase"))
            .child(btn(
                if show_side {
                    "收起目录"
                } else {
                    "显示目录"
                },
                Cmd::Fold,
                0,
                cx,
            ))
            .child(div().flex_1())
            .child(btn("导入", Cmd::Import, 0, cx))
            .child(btn("导出本章", Cmd::Export(0), 0, cx))
            .child(btn("导出整书", Cmd::Export(1), 0, cx))
            .child(btn("备份书架", Cmd::Export(2), 0, cx))
            .child(btn("保存", Cmd::Save, 1, cx));
        let mut tabs = row().gap_1().flex_wrap().min_w_0();
        for (m, name) in [
            (Mode::Write, "专注"),
            (Mode::Split, "分栏"),
            (Mode::Read, "预览"),
            (Mode::Ai, "AI 写作"),
            (Mode::Studio, "规划"),
            (Mode::Cards, "人物"),
            (Mode::Summary, "摘要"),
            (Mode::History, "历史"),
            (Mode::Replace, "替换"),
        ] {
            if locked && !matches!(m, Mode::Read | Mode::Studio | Mode::Cards) {
                continue;
            }
            tabs = tabs.child(btn(
                name,
                Cmd::Mode(m),
                u8::from(self.mode == m || (m == Mode::Ai && self.mode == Mode::Config)),
                cx,
            ))
        }
        let mut middle = col()
            .flex_1()
            .child(
                row()
                    .px_4()
                    .py_2()
                    .justify_between()
                    .when(
                        !narrow
                            && (!show_tools || !show_side || w.viewport_size().width > px(1220.)),
                        |el| {
                            el.child(label(format!(
                                "第 {} / {} 章",
                                c + 1,
                                self.lib.books[b].chapters.len()
                            )))
                        },
                    )
                    .child(tabs),
            )
            .child(
                div().px_4().child(
                    Input::new(&self.title)
                        .aria_label("章节标题")
                        .appearance(false)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(22.)),
                ),
            );
        if self.mode != Mode::Read && !locked {
            let mut bar = row().px_3().flex_wrap().gap_1().py_1();
            for (name, a, z) in [
                ("标题", "## ", ""),
                ("粗体", "**", "**"),
                ("斜体", "*", "*"),
                ("引用", "> ", ""),
                ("列表", "- ", ""),
                ("分隔", "\n---\n", ""),
            ] {
                bar = bar.child(btn(name, Cmd::Format(a, z), 0, cx))
            }
            middle = middle.child(bar)
        }
        let mut desk = div()
            .flex()
            .flex_1()
            .min_h_0()
            .pt_3()
            .border_t_1()
            .border_color(rgb(LINE));
        if self.mode != Mode::Read && !locked {
            desk = desk.child(
                div().flex_1().min_w_0().h_full().px_4().child(
                    Textarea::new(&self.body)
                        .aria_label("Markdown 正文")
                        .appearance(false)
                        .h(relative(1.))
                        .text_size(px(18.))
                        .line_height(px(32.)),
                ),
            )
        }
        if matches!(self.mode, Mode::Split | Mode::Read) {
            desk = desk.child(
                div()
                    .id("preview")
                    .overflow_y_scroll()
                    .px_5()
                    .flex_1()
                    .min_w_0()
                    .border_l_1()
                    .border_color(rgb(LINE))
                    .child(markdown(&raw)),
            )
        }
        middle = middle.child(desk);
        if locked && self.mode != Mode::Read {
            middle = col().flex_1().child(
                div()
                    .id("planning-board")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(self.planning_board(cx)),
            );
        }
        let mut content = div()
            .flex()
            .flex_1()
            .min_h_0()
            .when(show_side, |el| el.child(self.sidebar(cx)))
            .child(middle);
        if show_tools {
            let (id, panel) = match self.mode {
                Mode::Ai => ("writer", self.writer(cx)),
                Mode::Directions => ("directions", self.directions(cx)),
                Mode::Config => ("config", self.settings(cx)),
                Mode::Studio => ("studio", self.studio_panel(cx)),
                Mode::Team => ("team", self.team_panel(cx)),
                Mode::Cards => ("cards", self.cards(cx)),
                Mode::Summary => ("summary", self.summary_panel(cx)),
                Mode::History => ("history", self.versions(cx)),
                Mode::Replace => ("replace", self.replace_panel(cx)),
                _ => ("planning", self.studio_panel(cx)),
            };
            content = content.child(
                div()
                    .id(id)
                    .w(px(if narrow { 285. } else { 335. }))
                    .flex_shrink_0()
                    .border_l_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(0xfafaf6))
                    .overflow_y_scroll()
                    .p_4()
                    .child(panel),
            )
        }
        let bottom = row()
            .h(px(36.))
            .flex_shrink_0()
            .px_4()
            .border_t_1()
            .border_color(rgb(LINE))
            .child(label(if selected == 0 {
                format!("{count} 字符")
            } else {
                format!("{count} 字符 · 选中 {selected}")
            }))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(rgb(RED))
                    .child(self.status.clone()),
            )
            .child(label(if !self.error.is_empty() {
                self.error.clone()
            } else if self.dirty {
                "正在保存…".into()
            } else {
                "已保存到本地".into()
            }));
        col()
            .size_full()
            .font_family("Microsoft YaHei UI")
            .text_size(px(15.))
            .bg(rgb(PAPER))
            .text_color(rgb(INK))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.modifiers.control {
                    match e.keystroke.key.as_str() {
                        "h" => s.dispatch(Cmd::Mode(Mode::Replace), w, cx),
                        "s" => s.dispatch(Cmd::Save, w, cx),
                        "enter" if s.mode == Mode::Ai => s.dispatch(s.next_command(), w, cx),
                        _ => (),
                    }
                }
            }))
            .child(top)
            .child(content)
            .child(bottom)
    }
}
impl Desk {
    fn cards(&self, cx: &Context<Self>) -> Div {
        let cards = &self.lib.books[self.lib.pos().0].cards;
        let mut panel = col()
            .gap_2()
            .child(row().justify_between().child(heading("人物卡")).child(btn(
                "＋ 新人物",
                Cmd::AddCard,
                1,
                cx,
            )))
            .child(self.model_badge(Job::Cast, cx))
            .child(label("必填  ·  姓名、身份与目标"))
            .child(
                Textarea::new(&self.prompt)
                    .aria_label("人物要求")
                    .h(px(75.)),
            )
            .child(btn("AI 设计人物", Cmd::Generate(Job::Cast), 2, cx));
        if !cards.is_empty() {
            let mut names = row().gap_1().flex_wrap();
            for (i, c) in cards.iter().enumerate() {
                names = names.child(
                    btn(
                        if c.name.trim().is_empty() {
                            format!("人物 {}", i + 1)
                        } else {
                            c.name.clone()
                        },
                        Cmd::Card(i),
                        u8::from(i == self.card),
                        cx,
                    )
                    .max_w(px(238.)),
                )
            }
            panel = panel.child(names);
            for (hint, f) in workspace::CARD_FIELDS.into_iter().zip(&self.card_fields) {
                panel = panel
                    .child(label(hint))
                    .child(Input::new(f).aria_label(hint))
            }
            panel = panel.child(btn("删除当前人物", Cmd::RemoveCard, 0, cx));
        }
        panel
    }
    fn summary_panel(&self, cx: &Context<Self>) -> Div {
        let (b, c) = self.lib.pos();
        let book = &self.lib.books[b];
        let ch = &book.chapters[c];
        let mut panel = col()
            .gap_3()
            .child(heading("本章摘要"))
            .child(label("可手动编辑，或生成候选稿后确认采纳。"));
        if ch.stale {
            panel = panel
                .child(label("正文已修改，长期记忆暂用正文摘录。").text_color(rgb(RED)))
                .child(btn("已核对，继续使用此摘要", Cmd::ConfirmSummary, 1, cx))
        }
        panel = panel
            .child(
                Textarea::new(&self.summary)
                    .aria_label("本章摘要")
                    .h(px(185.)),
            )
            .child(self.model_badge(Job::Summary, cx))
            .child(btn("AI 生成摘要", Cmd::Summarize, 2, cx))
            .child(self.finalize_button(cx))
            .child(btn("＋ 新章", Cmd::NewChapter, 0, cx))
            .child(heading("长期记忆"))
            .child(btn(
                if self.prefs.memory_off {
                    "已关闭 · 点击启用"
                } else {
                    "已开启 · 点击关闭"
                },
                Cmd::Memory,
                1,
                cx,
            ));
        if !self.prefs.memory_off {
            let ctx = &self.memory_preview;
            panel = panel
                .child(label("按全文预览 · 创作资料、人物与最多 4 章前情"))
                .child(
                    label(if ctx.is_empty() {
                        "暂无相关人物或前情".into()
                    } else {
                        ctx.clone()
                    })
                    .line_height(px(23.)),
                )
        }
        panel
    }
    fn replace_panel(&self, cx: &Context<Self>) -> Div {
        let (b, _) = self.lib.pos();
        let book = &self.lib.books[b];
        let q = self.find.read(cx).value();
        let hits = book.matches(&q);
        let n: usize = hits.iter().map(|(_, n)| n).sum();
        let mut panel = col()
            .gap_2()
            .child(heading("全书替换"))
            .child(label(format!(
                "《{}》 · 仅匹配正文，区分大小写",
                book.title
            )))
            .child(label("查找"))
            .child(Input::new(&self.find).aria_label("查找").cleanable(true))
            .child(label("替换为"))
            .child(Input::new(&self.replacement).aria_label("替换为"))
            .child(label(format!("{} 章 · 共 {n} 处", hits.len())));
        if n > 0 {
            panel = panel
                .child(btn(
                    if self.replacement.read(cx).value().is_empty() {
                        "删除全部匹配文字"
                    } else {
                        "全部替换"
                    },
                    Cmd::ReplaceAll,
                    2,
                    cx,
                ))
                .child(label("执行前会为每个受影响的章节保存快照。"))
        }
        for (i, n) in hits {
            let ch = &book.chapters[i];
            let (left, right) = ch.markdown.split_once(q.as_ref()).unwrap();
            let snippet = format!(
                "{}【{}】{}",
                left.chars()
                    .rev()
                    .take(12)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>(),
                q,
                right.chars().take(22).collect::<String>()
            );
            panel = panel
                .child(
                    btn(
                        format!("{:02}  {} · {n} 处", i + 1, ch.title),
                        Cmd::Open(b, i),
                        1,
                        cx,
                    )
                    .justify_start(),
                )
                .child(label(snippet))
        }
        panel
    }
    fn versions(&self, cx: &Context<Self>) -> Div {
        let mut panel = col()
            .gap_2()
            .child(
                row()
                    .justify_between()
                    .child(heading("本章历史"))
                    .child(btn("保存快照", Cmd::Snapshot, 1, cx)),
            )
            .child(label(
                "保留最近 30 个版本。AI 写入、全书替换和恢复前自动保存。",
            ));
        let Some(v) = self.history.get(self.version) else {
            return panel.child(label("暂无历史版本"));
        };
        panel = panel
            .child(label(format!("{} · {}", v.date, v.reason)))
            .child(btn("恢复此版本", Cmd::Restore, 2, cx))
            .child(heading("版本列表"));
        let mut list = col()
            .id("versions")
            .overflow_y_scroll()
            .max_h(px(160.))
            .gap_1();
        for (i, item) in self.history.iter().enumerate() {
            list = list.child(
                btn(
                    format!("#{}  {}  {}", item.id, &item.date[5..], item.reason),
                    Cmd::Inspect(i),
                    u8::from(self.version == i),
                    cx,
                )
                .text_size(px(13.))
                .justify_start()
                .flex_shrink_0(),
            )
        }
        panel = panel
            .child(list)
            .child(heading("与当前稿对比"))
            .child(label("− 历史版本　+ 当前稿"));
        let old = &v.chapter;
        for (name, prev, now) in [
            ("标题", &old.title, self.title.read(cx).value()),
            ("摘要", &old.summary, self.summary.read(cx).value()),
            (
                "细纲",
                &old.notes.plan,
                self.lib.current().notes.plan.clone().into(),
            ),
            (
                "审稿",
                &old.notes.review,
                self.lib.current().notes.review.clone().into(),
            ),
            ("正文", &old.markdown, self.body.read(cx).value()),
        ] {
            if prev == now.as_ref() {
                panel = panel.child(label(format!("{name}相同")));
                continue;
            }
            panel = panel.child(label(name));
            let left = prev.split('\n').collect::<Vec<_>>();
            let right = now.split('\n').collect::<Vec<_>>();
            let diff = similar::TextDiff::configure()
                .timeout(Duration::from_millis(35))
                .diff_slices(&left, &right);
            for change in diff
                .iter_all_changes()
                .filter(|c| c.tag() != similar::ChangeTag::Equal)
                .take(200)
            {
                let plus = change.tag() == similar::ChangeTag::Insert;
                panel = panel.child(
                    div()
                        .p_2()
                        .text_size(px(14.))
                        .line_height(px(23.))
                        .bg(rgb(if plus { 0xe2f2e6 } else { ROSE }))
                        .child(format!(
                            "{} {}",
                            if plus { "+" } else { "−" },
                            if change.value().is_empty() {
                                "（空行）"
                            } else {
                                change.value()
                            }
                        )),
                )
            }
        }
        panel.child(label("各项最多显示 200 行差异，恢复时写入完整版本。"))
    }
}
