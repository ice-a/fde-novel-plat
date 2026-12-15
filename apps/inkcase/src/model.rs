use crate::store::Profile;
use anyhow::{Context, Result, bail, ensure};
use async_channel::Sender;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::oneshot;

pub const WRITE_CHAPTER: usize = 6;
pub const SKILLS: [(&str, &str); 7] = [
    (
        "续写",
        "承接最后一个场景，保持视角、叙述节奏和人物关系。只有设想时直接写开篇。",
    ),
    (
        "润色",
        "保留原意、人名、时间顺序与 Markdown 结构。改善措辞和口吻，只给润色后的正文。",
    ),
    (
        "改写",
        "按要求改写选段，未指定变化的情节事实和人物关系保持不变。",
    ),
    (
        "扩写",
        "细化动作、潜台词与环境，不改变情节结果，输出完整片段。",
    ),
    (
        "大纲",
        "分列后续章节、角色目标、冲突、转折、伏笔和回收时机。",
    ),
    (
        "审稿",
        "核查时间、人物动机、因果和视角，逐项引用原文并给出修改建议。",
    ),
    ("写本章", "按本章细纲和前情完成一章。已有正文时接续到章末。"),
];

pub enum Event {
    Models(Vec<String>),
    Chunk(String),
    Finished(String),
}
pub struct Request {
    pub base: String,
    pub key: String,
    pub body: Option<Value>,
    wait: Duration,
}
pub fn endpoint(url: &str) -> Result<String> {
    if url.trim().starts_with("https://") {
        let u = reqwest::Url::parse(url.trim()).context("请检查 HTTPS 地址")?;
        ensure!(
            u.has_host()
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
                && u.port() != Some(0),
            "服务地址不能含用户名、密码、查询参数或片段"
        );
        let base = u.as_str().trim_end_matches('/');
        ensure!(
            !base.ends_with("/chat/completions") && !base.ends_with("/models"),
            "请填写接口根地址，去掉 /chat/completions 或 /models"
        );
        return Ok(if u.path() == "/" {
            format!("{base}/v1")
        } else {
            base.to_owned()
        });
    }
    let raw = url.trim().trim_end_matches('/');
    let host = raw.strip_suffix("/v1").unwrap_or(raw);
    let port = host
        .strip_prefix("http://127.0.0.1:")
        .or_else(|| host.strip_prefix("http://localhost:"))
        .unwrap_or(host);
    ensure!(
        port.bytes().all(|x| x.is_ascii_digit()),
        "请填写本机端口或 HTTPS 服务根地址"
    );
    let port = port.parse::<u16>().context("请检查本机端口")?;
    ensure!(port != 0, "端口不能为零");
    Ok(format!("http://127.0.0.1:{port}/v1"))
}
impl Request {
    pub fn new(cfg: &Profile, key: String, messages: Option<Value>) -> Result<Self> {
        let base = endpoint(&cfg.url)?;
        let secs = cfg.seconds.trim().parse::<u64>().unwrap_or(0);
        ensure!((10..=3600).contains(&secs), "空闲超时范围为 10 至 3600 秒");
        let mut body = None;
        if let Some(messages) = messages {
            let tokens = cfg.tokens.trim().parse::<u32>().unwrap_or(0);
            ensure!(
                (64..=65536).contains(&tokens),
                "输出上限为 64 至 65536 tokens"
            );
            ensure!(!cfg.model.trim().is_empty(), "先输入模型 ID 或读取列表");
            let mut b = json!({"messages":messages,"model":cfg.model.trim(),"temperature":0.78,"stream":true,"max_tokens":tokens});
            if cfg.no_thinking {
                b["thinking"] = json!({"type":"disabled"});
            }
            body = Some(b);
        }
        Ok(Self {
            base,
            key,
            body,
            wait: Duration::from_secs(secs),
        })
    }
    pub fn start(self) -> (oneshot::Sender<()>, async_channel::Receiver<Event>) {
        let (tx, rx) = async_channel::unbounded();
        let (stop, cancel) = oneshot::channel();
        std::thread::spawn(move || {
            let result=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(anyhow::Error::from).and_then(|rt|rt.block_on(async{tokio::select!{_ =cancel=> Ok("已停止，保留已收到的文字"),r=self.run(&tx)=>r}}));
            let status = match result {
                Ok(s) => s.into(),
                Err(e) => format!("{e}"),
            };
            let _ = tx.send_blocking(Event::Finished(status));
        });
        (stop, rx)
    }
    async fn run(self, tx: &Sender<Event>) -> Result<&'static str> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(self.wait)
            .build()?;
        let listing = self.body.is_none();
        let mut req = if let Some(body) = self.body {
            client
                .post(format!("{}/chat/completions", self.base))
                .json(&body)
        } else {
            client
                .get(format!("{}/models", self.base))
                .timeout(Duration::from_secs(20))
        };
        if !self.key.trim().is_empty() {
            req = req.bearer_auth(self.key.trim());
        }
        let mut res = req.send().await.map_err(net_error)?;
        match res.status().as_u16() {
            200..=299 => (),
            401 | 403 => bail!("鉴权失败，请检查 API Key 和模型权限"),
            400 | 413 | 422 => bail!("请检查模型和上下文长度，或关闭禁用思考选项"),
            429 => bail!("请求过多，请稍后重试"),
            code => bail!("服务返回 HTTP {code}，请检查服务地址和模型"),
        }
        if listing {
            let data: Value = res.json().await.map_err(net_error)?;
            let mut ids = Vec::new();
            if let Some(arr) = data["data"].as_array() {
                for item in arr {
                    if let Some(id) = item["id"].as_str().filter(|s| !s.is_empty()) {
                        ids.push(id.to_owned())
                    }
                }
            }
            ensure!(!ids.is_empty(), "服务没有返回模型 ID");
            let _ = tx.send(Event::Models(ids)).await;
            return Ok("已读取模型列表");
        }
        let json_mode = res
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|h| h.contains("application/json"));
        let mut stream = Stream::default();
        if json_mode {
            let data = res.json().await.map_err(net_error)?;
            stream.frame(data, tx)?;
            stream.done = true;
        } else {
            while let Some(bytes) = res.chunk().await.map_err(net_error)? {
                stream.feed(&bytes, tx)?;
                if stream.done {
                    break;
                }
            }
            if !stream.done {
                stream.feed(b"\n", tx)?;
            }
        }
        ensure!(stream.done, "连接中断，已保留收到的文字");
        ensure!(stream.seen, "模型没有返回正文，请检查参数或增加输出上限");
        Ok(if stream.cut {
            "达到输出上限，可追加后续写"
        } else {
            "生成完成"
        })
    }
}
fn net_error(e: reqwest::Error) -> anyhow::Error {
    anyhow::anyhow!(if e.is_timeout() {
        "模型等待超时，已保留收到的文字。可调高空闲超时"
    } else if e.is_connect() {
        "无法连接，请检查模型服务地址和网络"
    } else {
        "请求中断或格式不兼容，已保留收到的文字"
    })
}
#[derive(Default)]
struct Stream {
    pending: Vec<u8>,
    seen: bool,
    done: bool,
    cut: bool,
}
impl Stream {
    fn feed(&mut self, bytes: &[u8], tx: &Sender<Event>) -> Result<()> {
        self.pending.extend_from_slice(bytes);
        while let Some(n) = self.pending.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = self.pending.drain(..=n).collect();
            let Some(val) = std::str::from_utf8(&line)?.trim().strip_prefix("data:") else {
                continue;
            };
            let val = val.trim();
            if val == "[DONE]" {
                self.done = true;
                break;
            }
            if !val.is_empty() {
                self.frame(serde_json::from_str(val).context("模型流格式错误")?, tx)?;
            }
            if self.done {
                break;
            }
        }
        ensure!(
            self.pending.len() < 4 * 1024 * 1024,
            "模型返回了过长的数据行"
        );
        Ok(())
    }
    fn frame(&mut self, v: Value, tx: &Sender<Event>) -> Result<()> {
        ensure!(v["error"].is_null(), "模型服务返回错误，已保留收到的文字");
        let c = &v["choices"][0];
        if let Some(s) = c["delta"]["content"]
            .as_str()
            .or_else(|| c["message"]["content"].as_str())
        {
            self.seen |= !s.trim().is_empty();
            let _ = tx.try_send(Event::Chunk(s.into()));
        }
        if let Some(reason) = c["finish_reason"].as_str().filter(|r| !r.is_empty()) {
            self.done = true;
            self.cut = reason == "length";
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback() {
        for u in [
            "http://127.0.0.1:3425@host/",
            "http://example.com",
            "https://user:pass@example.org",
            "https://example.org?key=1",
            "0",
            "65536",
            "127.0.0.1:3425?q=x",
        ] {
            assert!(
                Request::new(
                    &Profile {
                        url: u.into(),
                        ..Default::default()
                    },
                    String::new(),
                    None
                )
                .is_err()
            )
        }
    }
    #[test]
    fn fragments() {
        let (tx, rx) = async_channel::unbounded();
        let mut s = Stream::default();
        let raw = ": ping\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"云海\"}}]}\r\ndata: {\"choices\":[{\"finish_reason\":\"length\"}]}\n";
        for b in raw.as_bytes() {
            s.feed(&[*b], &tx).unwrap();
        }
        assert!(s.done && s.cut);
        assert!(matches!(rx.try_recv(),Ok(Event::Chunk(t)) if t=="云海"));
    }
    #[test]
    fn controls() {
        let r = Request::new(&Profile::default(), String::new(), Some(json!([]))).unwrap();
        assert_eq!(r.body.unwrap()["thinking"]["type"], "disabled");
        assert_eq!(r.wait.as_secs(), 600);
    }
    #[test]
    #[ignore = "uses explicitly configured local model"]
    fn live() {
        let cfg = Profile::default();
        let key = std::env::var("INKCASE_TEST_KEY").unwrap();
        for messages in [
            None,
            Some(
                json!([{"role":"user","content":"请用中文写一篇完整的重生小说，1200字左右。开头是重生那天我先把报纸退了。写出一个具体、出人意料的结局。只输出小说。"}]),
            ),
        ] {
            let listing = messages.is_none();
            let (_stop, rx) = Request::new(&cfg, key.clone(), messages).unwrap().start();
            let mut output = String::new();
            let mut found = false;
            while let Ok(ev) = rx.recv_blocking() {
                match ev {
                    Event::Models(ids) => found = ids.contains(&cfg.model),
                    Event::Chunk(t) => output.push_str(&t),
                    Event::Finished(s) => {
                        println!("{s}，{} 字符", output.chars().count());
                        if listing {
                            assert!(found)
                        } else {
                            assert_eq!(s, "生成完成");
                            assert!(output.chars().count() > 300)
                        }
                        break;
                    }
                }
            }
        }
    }
}
