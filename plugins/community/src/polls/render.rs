//! A poll as skin blocks (escape by construction): the question as a heading and the
//! options as a list, with counts only when the viewer may see results. The wrapper
//! carries fixed classes and the ULID id only; a voting form is the host's island.

use lilith_skin::render::Block;

use super::{Poll, PollResult, Polls, Results, Viewer};

impl Poll {
    /// The blocks for this poll; `results` = counts the viewer may see.
    pub fn blocks(&self, results: Option<&Results>) -> Vec<Block> {
        let items = self
            .options
            .iter()
            .enumerate()
            .map(|(i, o)| match results {
                Some(r) => {
                    let n = r.counts.get(i).copied().unwrap_or(0);
                    format!("{o} ({n} vote{})", if n == 1 { "" } else { "s" })
                }
                None => o.clone(),
            })
            .collect();
        let mut out = vec![
            Block::Heading {
                level: 3,
                text: self.question.clone(),
            },
            Block::List {
                ordered: false,
                items,
            },
        ];
        if results.is_none() {
            out.push(Block::Paragraph {
                text: "Results are hidden for now.".into(),
            });
        }
        out
    }

    /// The blocks rendered inside a fixed `li-poll` wrapper.
    pub fn html(&self, results: Option<&Results>) -> String {
        let id_ok = self.id.len() == 26 && self.id.bytes().all(|b| b.is_ascii_alphanumeric());
        let id = if id_ok { self.id.as_str() } else { "" };
        let inner: String = self.blocks(results).iter().map(Block::html).collect();
        format!("<section class=\"li-poll\" id=\"poll-{id}\">{inner}</section>")
    }
}

impl Polls {
    /// Poll `id` rendered for `viewer` (counts only when visible to them).
    pub fn html_for(&self, id: &str, viewer: Viewer<'_>) -> PollResult<String> {
        let p = self.get(id)?;
        let r = self.results_for(&p, viewer)?;
        Ok(p.html(r.as_ref()))
    }
}
