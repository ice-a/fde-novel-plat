use super::*;
use std::path::PathBuf;
fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("INKCASE_DATA_DIR").unwrap())
}
pub fn prepare() {
    assert!(!dir().exists(), "smoke requires new test directory");
}
pub fn run(desk: Entity<Desk>, cx: &mut App) {
    let handle = cx.windows()[0];
    let port = mock_model(false);
    let world_port = mock_model(true);
    cx.spawn(async move |cx| {
        for step in 0..28 {
            cx.background_executor()
                .timer(Duration::from_millis(850))
                .await;
            if matches!(step, 5 | 7 | 16..=19 | 21 | 22 | 24) {
                for _ in 0..100 {
                    if desk
                        .downgrade()
                        .update_in(cx, |s, _, _| s.stop.is_none())
                        .unwrap()
                    {
                        break;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                }
            }
            // Force a fresh frame even if Windows has hidden the smoke window.
            cx.update_window(handle, |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })
            .unwrap();
            desk.downgrade()
                .update_in(cx, |s, w, cx| {
                    w.render_to_image()
                        .unwrap()
                        .save(dir().join(format!("{step}.png")))
                        .unwrap();
                    match step {
                        0 => s.dispatch(Cmd::Mode(Mode::Config), w, cx),
                        1 => {
                            assert!(s.action(Cmd::NewChapter, w, cx).is_err());
                            assert!(s.action(Cmd::Run, w, cx).is_err());
                            assert!(s.action(Cmd::Mode(Mode::Split), w, cx).is_err());
                            assert!(s.action(Cmd::Generate(Job::Plan), w, cx).is_err());
                            for (t, v) in [
                                (Job::Brief, "雨夜归乡"),
                                (Job::World, "城南"),
                                (Job::Outline, "重寻旧友"),
                            ] {
                                s.action(Cmd::Document(t), w, cx).unwrap();
                                s.notes.update(cx, |f, cx| f.set_value(v, w, cx));
                                s.changed(cx);
                            }
                            s.action(Cmd::AddCard, w, cx).unwrap();
                            s.card_fields[0].update(cx, |f, cx| f.set_value("谢临安", w, cx));
                            s.card_fields[1].update(cx, |f, cx| f.set_value("旧友", w, cx));
                            s.changed(cx);
                            s.action(Cmd::ConfirmStory, w, cx).unwrap();
                        }
                        2 => {
                            s.action(Cmd::NewChapter, w, cx).unwrap();
                            confirm_scene(s, w, cx);
                            s.body
                                .update(cx, |f, cx| f.replace("云海初晴。".repeat(4000), w, cx));
                            s.dispatch(Cmd::Mode(Mode::Write), w, cx)
                        }
                        3 => {
                            assert_eq!(s.lib.current().markdown.chars().count(), 20000);
                            assert!(!s.dirty);
                            s.dispatch(Cmd::Open(0, 0), w, cx);
                            confirm_scene(s, w, cx);
                        }
                        4 => {
                            assert_eq!(s.lib.books[0].cards[0].name, "谢临安");
                            s.dispatch(Cmd::Mode(Mode::Summary), w, cx);
                            s.url
                                .update(cx, |f, cx| f.set_value(port.to_string(), w, cx));
                            s.changed(cx);
                            s.action(Cmd::Summarize, w, cx).unwrap();
                        }
                        5 => {
                            assert_eq!(s.draft, "雨夜故人归来。");
                            assert!(s.lib.current().summary.is_empty());
                            s.action(Cmd::AcceptSummary, w, cx).unwrap();
                            assert_eq!(s.lib.current().summary, "雨夜故人归来。");
                        }
                        6 => {
                            s.dispatch(Cmd::Open(0, 1), w, cx);
                            confirm_scene(s, w, cx);
                            s.prompt.update(cx, |f, cx| f.set_value("写谢临安", w, cx));
                            s.action(Cmd::Run, w, cx).unwrap();
                        }
                        7 => {
                            assert_eq!(s.draft, "后来，谢临安再没见过那盏灯。");
                            assert!(
                                s.context.contains("旧友") && s.context.contains("雨夜故人归来。")
                            );
                            s.dispatch(Cmd::Open(0, 0), w, cx);
                            assert!(s.action(Cmd::Apply(true), w, cx).is_err());
                            s.clear_draft();
                            s.src = Some(Snapshot {
                                chapter: s.lib.selected.clone(),
                                text: s.lib.current().markdown.clone(),
                                range: 0..0,
                            });
                            s.draft = "后来，谢临安再没见过那盏灯。".into();
                            s.draft_plan = s.lib.books[0].generation_key(0, Job::Prose, false);
                            s.dispatch(Cmd::Apply(true), w, cx);
                            s.dispatch(Cmd::Mode(Mode::History), w, cx);
                            assert_eq!(s.history.len(), 2);
                            assert!(s.lib.current().stale);
                        }
                        8 => {
                            s.dispatch(Cmd::Mode(Mode::Replace), w, cx);
                            s.find.update(cx, |f, cx| f.set_value("谢临安", w, cx));
                            s.replacement
                                .update(cx, |f, cx| f.set_value("谢平安", w, cx));
                        }
                        9 => {
                            s.dispatch(Cmd::Mode(Mode::Config), w, cx);
                            s.dispatch(Cmd::AddProfile, w, cx);
                            assert_eq!(s.prefs.profiles.len(), 1);
                        }
                        10 => {
                            s.dispatch(Cmd::Profile(0), w, cx);
                            assert_eq!(s.prefs.active.name, "默认配置");
                            s.dispatch(Cmd::Open(0, 1), w, cx);
                            s.dispatch(Cmd::Mode(Mode::Summary), w, cx);
                            assert!(s.summary.read(cx).value().is_empty());
                        }
                        11 => {
                            s.dispatch(Cmd::Open(0, 0), w, cx);
                            s.dispatch(Cmd::Mode(Mode::History), w, cx);
                            assert_eq!(s.history.len(), 2);
                            assert_eq!(s.summary.read(cx).value().as_ref(), "雨夜故人归来。");
                            s.dispatch(Cmd::Inspect(1), w, cx);
                        }
                        12 => {
                            s.dispatch(Cmd::Mode(Mode::Ai), w, cx);
                            s.fold = false;
                            w.resize(size(px(850.), px(600.)));
                        }
                        13 => {
                            w.resize(size(px(1290.), px(820.)));
                            s.action(Cmd::NewBook, w, cx).unwrap();
                            assert!(s.action(Cmd::ConfirmStory, w, cx).is_err());
                            assert!(s.action(Cmd::Batch, w, cx).is_err());
                            s.notes.update(cx, |f, cx| f.set_value("海上永夜", w, cx));
                            s.changed(cx);
                            s.action(Cmd::Assign(Job::Outline), w, cx).unwrap();
                            s.action(Cmd::Profile(0), w, cx).unwrap();
                            s.url
                                .update(cx, |f, cx| f.set_value(world_port.to_string(), w, cx));
                            s.model
                                .update(cx, |f, cx| f.set_value("world-model", w, cx));
                            s.key.update(cx, |f, cx| f.set_value("fixture-key", w, cx));
                            s.action(Cmd::Assign(Job::World), w, cx).unwrap();
                            s.action(Cmd::Mode(Mode::Team), w, cx).unwrap();
                        }
                        14 => {
                            s.action(Cmd::Profile(0), w, cx).unwrap();
                            s.action(Cmd::Document(Job::World), w, cx).unwrap();
                        }
                        15 => s.action(Cmd::Generate(Job::World), w, cx).unwrap(),
                        16 => {
                            assert_eq!(s.draft, "潮水只在午夜退去");
                            s.action(Cmd::AcceptDocument, w, cx).unwrap();
                            s.action(Cmd::Generate(Job::Outline), w, cx).unwrap();
                        }
                        17 => {
                            assert!(s.context.contains("潮水只在午夜退去"));
                            s.action(Cmd::AcceptDocument, w, cx).unwrap();
                            s.action(Cmd::Generate(Job::Cast), w, cx).unwrap();
                        }
                        18 => {
                            s.action(Cmd::AcceptDocument, w, cx).unwrap();
                            assert_eq!(s.lib.books[1].cards[0].name, "阿渡");
                            assert!(s.action(Cmd::Generate(Job::Plan), w, cx).is_err());
                            s.action(Cmd::ConfirmStory, w, cx).unwrap();
                            assert!(s.action(Cmd::ConfirmPlan, w, cx).is_err());
                            s.action(Cmd::Batch, w, cx).unwrap();
                        }
                        19 => {
                            assert!(s.context.contains("阿渡"));
                            s.action(Cmd::AcceptDocument, w, cx).unwrap();
                            assert_eq!(s.lib.current().notes.plan, "第一幕抵达灯塔");
                            assert_eq!(s.lib.books[1].chapters.len(), 2);
                            assert!(s.action(Cmd::Run, w, cx).is_err());
                            assert!(s.lib.current().markdown.is_empty());
                        }
                        20 => {
                            s.action(Cmd::ConfirmPlan, w, cx).unwrap();
                            s.action(Cmd::Run, w, cx).unwrap();
                        }
                        21 => {
                            s.events.update(cx, |f, cx| f.set_value("港口停运", w, cx));
                            s.changed(cx);
                            s.action(Cmd::Apply(true), w, cx).unwrap();
                            assert_eq!(s.lib.current().markdown, "阿渡推开了门。");
                        }
                        22 => {
                            assert_eq!(s.lib.current().notes.options.len(), 3, "{}", s.status);
                            s.action(Cmd::ToggleDirection(0), w, cx).unwrap();
                            s.action(Cmd::ToggleDirection(2), w, cx).unwrap();
                        }
                        23 => s.action(Cmd::Weave, w, cx).unwrap(),
                        24 => {
                            assert_eq!(
                                studio::parse_next(&s.draft).unwrap().plan,
                                "船长调查钟声，码头遭封锁"
                            );
                            assert_eq!(s.lib.books[1].chapters[1].notes.plan, "寻找信号");
                            s.action(Cmd::Discard, w, cx).unwrap();
                            s.action(Cmd::Open(1, 1), w, cx).unwrap();
                            assert!(s.action(Cmd::Run, w, cx).is_err());
                        }
                        25 => s.action(Cmd::Open(1, 0), w, cx).unwrap(),
                        26 => s.action(Cmd::Mode(Mode::Directions), w, cx).unwrap(),
                        _ => {
                            let (_, lib, prefs) = Store::open().unwrap();
                            assert!(lib.current().notes.options[2].selected);
                            assert_eq!(lib.current().notes.events, "港口停运");
                            assert_eq!(lib.books[1].story.world, "潮水只在午夜退去");
                            assert!(lib.books[1].writable(0) && !lib.books[1].writable(1));
                            assert_eq!(lib.books[1].story.outline, "归航后拯救小岛");
                            assert_eq!(prefs.assigned(Job::World).unwrap().model, "world-model");
                            assert!(prefs.assigned(Job::World).unwrap().session_key.is_empty());
                            std::fs::write(dir().join("ok"), "OK").unwrap();
                            cx.quit()
                        }
                    }
                })
                .unwrap();
        }
    })
    .detach();
}

fn confirm_scene(s: &mut Desk, w: &mut Window, cx: &mut Context<Desk>) {
    s.action(Cmd::Document(Job::Plan), w, cx).unwrap();
    s.notes.update(cx, |f, cx| f.set_value("雨夜归来", w, cx));
    s.changed(cx);
    s.action(Cmd::ConfirmPlan, w, cx).unwrap();
}
fn mock_model(world: bool) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let replies: &[&str] = if world {
            &["潮水只在午夜退去"]
        } else {
            &[
                "雨夜故人归来。",
                "后来，谢临安再没见过那盏灯。",
                "归航后拯救小岛",
                r#"[{"name":"阿渡","identity":"船长","personality":"沉默","relationships":"独子","status":"离岛"}]"#,
                r#"[{"title":"归航","plan":"第一幕抵达灯塔"},{"title":"回声","plan":"寻找信号"}]"#,
                "阿渡推开了门。",
                r#"[{"title":"追查钟声","plot":"沿石阶寻找午夜钟声的源头。","anchor":"灯塔只在退潮后开放"},{"title":"旧友重逢","plot":"追问失踪旧友。","anchor":"船长离岛"},{"title":"封锁港口","plot":"码头突遭封锁，船长改走水路。","anchor":"港口停运"}]"#,
                r#"[{"title":"回声","plan":"船长调查钟声，码头遭封锁"}]"#,
            ]
        };
        for (i, reply) in replies.iter().enumerate() {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut len = 0;
            let mut auth = false;
            for line in reader.by_ref().lines() {
                let line = line.unwrap();
                auth |= line.eq_ignore_ascii_case("authorization: Bearer fixture-key");
                if line.is_empty() {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                    len = value.parse().unwrap()
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let req: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let input = req["messages"][1]["content"].as_str().unwrap();
            assert_eq!(world, auth);
            if world {
                assert_eq!(req["model"], "world-model");
                assert!(input.contains("海上永夜"));
            } else if i == 0 {
                assert!(
                    req["messages"][0]["content"]
                        .as_str()
                        .unwrap()
                        .contains("只输出摘要")
                );
                assert!(input.contains("城南的雨"))
            } else if i == 1 {
                assert!(
                    input.contains("雨夜故人归来。")
                        && input.contains("旧友")
                        && !input.contains("长夜侯府抄家")
                )
            } else {
                if i == 5 {
                    assert!(input.contains("第一幕抵达灯塔"));
                }
                if i >= 6 {
                    assert!(
                        input.contains("阿渡推开了门")
                            && input.contains("港口停运")
                            && input.contains("寻找信号")
                    );
                }
                if i == 7 {
                    assert!(
                        input.contains("沿石阶")
                            && input.contains("改走水路")
                            && !input.contains("追问失踪旧友")
                    );
                }
                assert!(input.contains("潮水只在午夜退去") && !input.contains("谢临安"));
            }
            let event = json!({"choices":[{"delta":{"content":reply},"finish_reason":"stop"}]});
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {event}\n\n").unwrap();
        }
    });
    port
}
