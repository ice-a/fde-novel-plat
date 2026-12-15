//! Bounded, local retrieval. Only consider earlier chapters of this book.
use crate::store::{Book, Card, Chapter};
use std::collections::HashSet;

fn pairs(s: &str) -> impl Iterator<Item = (char, char)> + '_ {
    s.chars()
        .zip(s.chars().skip(1))
        .filter(|(a, b)| a.is_alphanumeric() && b.is_alphanumeric())
}
fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}
// Keep the premise and the end goal, then retrieve relevant sections from the middle.
pub fn relevant(text: &str, limit: usize, query: &str) -> String {
    let chars: Vec<_> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_owned();
    }
    let keys: HashSet<_> = pairs(query).collect();
    let mut chunks: Vec<_> = chars
        .chunks(limit / 5)
        .enumerate()
        .map(|(i, chunk)| {
            let part: String = chunk.iter().collect();
            let score = pairs(&part)
                .filter(|p| keys.contains(p))
                .collect::<HashSet<_>>()
                .len();
            (i, score, part)
        })
        .collect();
    let last = chunks.len() - 1;
    chunks.sort_by_key(|(i, score, _)| std::cmp::Reverse((*i == 0 || *i == last, *score, *i)));
    chunks.truncate(5);
    chunks.sort_by_key(|(i, _, _)| *i);
    chunks
        .into_iter()
        .map(|(_, _, s)| s)
        .collect::<Vec<_>>()
        .join("\n…\n")
}
pub fn card_text(c: &Card) -> String {
    let mut text = format!("人物「{}」", clip(&c.name, 48));
    for (field, value, limit) in [
        ("身份", &c.identity, 80),
        ("性格", &c.personality, 80),
        ("关系", &c.relationships, 120),
        ("状态", &c.status, 100),
    ] {
        if !value.trim().is_empty() {
            text.push_str(&format!("  {field}：{}", clip(value, limit)))
        }
    }
    text
}
fn source(c: &Chapter) -> &str {
    if c.stale || c.summary.trim().is_empty() {
        &c.markdown
    } else {
        &c.summary
    }
}

pub fn recall(book: &Book, current: usize, query: &str) -> String {
    let keys: HashSet<_> = pairs(query).collect();
    let mut result = vec![];
    let mut names = vec![];
    for card in &book.cards {
        let name = card.name.trim();
        if !name.is_empty() && query.contains(name) {
            names.push(name);
            result.push(card_text(card));
            if names.len() == 5 {
                break;
            }
        }
    }
    let mut ranked = vec![];
    for (i, ch) in book.chapters[..current].iter().enumerate() {
        let text = source(ch);
        if text.trim().is_empty() {
            continue;
        }
        let hits = pairs(text)
            .filter(|pair| keys.contains(pair))
            .take(300)
            .collect::<HashSet<_>>()
            .len();
        let score = hits + names.iter().filter(|n| text.contains(**n)).count() * 20;
        if score > 0 || i + 1 == current {
            ranked.push((score, i));
        }
    }
    ranked.sort_unstable_by(|a, b| b.cmp(a));
    ranked.truncate(4);
    ranked.sort_unstable_by_key(|x| x.1);
    for (_, i) in ranked {
        let ch = &book.chapters[i];
        let text = source(ch);
        let kind = if ch.stale || ch.summary.trim().is_empty() {
            "摘录"
        } else {
            "摘要"
        };
        let count = text.chars().count();
        let start = if count <= 450 {
            0
        } else {
            names
                .iter()
                .find_map(|n| text.find(n).map(|at| text[..at].chars().count()))
                .or_else(|| pairs_index(text, &keys))
                .map(|at| at.saturating_sub(100))
                .unwrap_or(count - 450)
                .min(count - 450)
        };
        let excerpt = text.chars().skip(start).take(450).collect::<String>();
        result.push(format!(
            "第 {} 章「{}」{}：{}",
            i + 1,
            clip(&ch.title, 60),
            kind,
            excerpt
        ));
    }
    result.join("\n")
}
fn pairs_index(text: &str, keys: &HashSet<(char, char)>) -> Option<usize> {
    text.chars()
        .zip(text.chars().skip(1))
        .position(|pair| keys.contains(&pair))
}

impl Book {
    pub fn matches(&self, needle: &str) -> Vec<(usize, usize)> {
        if needle.is_empty() {
            return vec![];
        }
        self.chapters
            .iter()
            .enumerate()
            .filter_map(|(i, ch)| {
                let n = ch.markdown.matches(needle).count();
                (n > 0).then_some((i, n))
            })
            .collect()
    }
    pub fn replace(&mut self, needle: &str, to: &str) -> Vec<String> {
        if needle == to {
            return vec![];
        }
        self.matches(needle)
            .into_iter()
            .map(|(i, _)| {
                let ch = &mut self.chapters[i];
                ch.edit(ch.markdown.replace(needle, to));
                ch.id.clone()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retrieval_boundary() {
        let mut b = Book::new("海");
        b.chapters[0].edit("夏明归来".into());
        b.chapters[0].set_summary("夏明在灯塔".into());
        b.cards.push(Card {
            name: "夏明".into(),
            identity: "医生".into(),
            ..Default::default()
        });
        b.chapters.push(Chapter::new("今", "夏明离开"));
        b.chapters.push(Chapter::new("明", "夏明失踪"));
        let q = recall(&b, 1, "夏明");
        assert!(
            q.contains("医生") && q.contains("灯塔") && !q.contains("失踪") && !q.contains("离开")
        );
        b.chapters[0].edit("收到电报".into());
        let q = recall(&b, 1, "电报");
        assert!(!q.contains("医生") && q.contains("电报") && !q.contains("灯塔"));
        assert!(recall(&b, 0, "电报").is_empty());
    }
    #[test]
    fn chinese_replace() {
        let mut b = Book::new("陆沉");
        b.chapters[0].edit("陆沉又见陆沉。".into());
        b.chapters[0].set_summary("陆沉".into());
        b.chapters.push(Chapter::new("陆沉", "陆沉来了"));
        assert_eq!(b.matches("陆沉"), [(0, 2), (1, 1)]);
        assert!(b.replace("", "x").is_empty());
        assert_eq!(b.replace("陆沉", "陆遥").len(), 2);
        assert!(b.chapters[0].stale);
        assert_eq!(b.chapters[0].markdown, "陆遥又见陆遥。");
        assert_eq!(b.chapters[1].title, "陆沉");
    }
}
