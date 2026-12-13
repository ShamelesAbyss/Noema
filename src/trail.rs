//! Bounded, local history of actual API responses. Generated text never enters it.
use serde::{Deserialize, Serialize};

pub const MAX_DISCOVERIES: usize = 24;
const MAX_EXTRACT_CHARS: usize = 24_000;
const MAX_LINKS: usize = 64;
pub(crate) const MAX_TITLE_CHARS: usize = 160;
const PROVIDER: &str = "en.wikipedia.org";
const SCHEMA: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovery {
    pub title: String,
    pub extract: String,
    pub linked_titles: Vec<String>,
    pub retrieved_unix: u64,
    pub arrived_from: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trail {
    schema: u8,
    provider: String,
    entries: Vec<Discovery>,
}

/// Evidence types stay distinct even when both connect the same two discoveries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionKind {
    SourceLink,
    Journey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Connection {
    pub from: usize,
    pub to: usize,
    pub kind: ConnectionKind,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            provider: PROVIDER.to_owned(),
            entries: Vec::new(),
        }
    }
}

impl Trail {
    pub fn entries(&self) -> &[Discovery] {
        &self.entries
    }

    pub fn connections(&self) -> Vec<Connection> {
        let key = |title: &str| title.replace('_', " ");
        let titles: Vec<_> = self.entries.iter().map(|page| key(&page.title)).collect();
        let find = |title: &str| {
            // Legacy caches clipped at this boundary. Do not assert identity when
            // either title might be only a prefix of the source article title.
            if title.chars().count() >= MAX_TITLE_CHARS {
                return None;
            }
            let lookup = key(title);
            titles.iter().position(|title| *title == lookup)
        };
        let mut result = Vec::new();
        for (id, page) in self.entries.iter().enumerate() {
            if page.title.chars().count() >= MAX_TITLE_CHARS {
                continue;
            }
            if let Some(from) = page
                .arrived_from
                .as_deref()
                .and_then(find)
                .filter(|&i| i != id)
            {
                result.push(Connection {
                    from,
                    to: id,
                    kind: ConnectionKind::Journey,
                });
            }
            let mut linked = [false; MAX_DISCOVERIES];
            for to in page.linked_titles.iter().filter_map(|title| find(title)) {
                if to != id && !linked[to] {
                    linked[to] = true;
                    result.push(Connection {
                        from: id,
                        to,
                        kind: ConnectionKind::SourceLink,
                    });
                }
            }
        }
        result
    }

    /// In-memory capture fixture, never saved or registered as a retrieved article.
    pub fn demo() -> Self {
        let mut trail = Self::default();
        for (title, parent, links) in [
            ("Vesper Gyre", None, vec!["Glass Coves", "Tidal Garden"]),
            ("Glass Coves", Some("Vesper Gyre"), vec!["Luminous Drift"]),
            ("Luminous Drift", Some("Glass Coves"), vec!["Quiet Orbit"]),
            (
                "Quiet Orbit",
                Some("Luminous Drift"),
                vec!["Vesper Gyre", "Tidal Garden"],
            ),
            ("Tidal Garden", Some("Quiet Orbit"), vec!["Vesper Gyre"]),
        ] {
            trail.record(Discovery {
                title: title.into(),
                extract: "Synthetic capture fixture. No article was retrieved.".into(),
                linked_titles: links.into_iter().map(str::to_owned).collect(),
                retrieved_unix: 0,
                arrived_from: parent.map(str::to_owned),
            });
        }
        trail
    }

    pub fn record(&mut self, mut page: Discovery) {
        page.title = shorten(&page.title, MAX_TITLE_CHARS);
        page.extract = shorten(&page.extract, MAX_EXTRACT_CHARS);
        page.arrived_from = page.arrived_from.map(|s| shorten(&s, MAX_TITLE_CHARS));
        page.linked_titles
            .retain(|s| !s.trim().is_empty() && !s.contains(':'));
        page.linked_titles.truncate(MAX_LINKS);
        for title in &mut page.linked_titles {
            *title = shorten(title, MAX_TITLE_CHARS);
        }
        if page.title.trim().is_empty() || page.extract.trim().is_empty() {
            return;
        }
        self.entries
            .retain(|old| !old.title.eq_ignore_ascii_case(&page.title));
        self.entries.insert(0, page);
        self.entries.truncate(MAX_DISCOVERIES);
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Wikipedia trail exceeds the local file budget.".into());
        }
        let trail: Self = serde_json::from_slice(bytes)
            .map_err(|e| format!("Could not read Wikipedia trail: {e}"))?;
        if trail.schema != SCHEMA
            || trail.provider != PROVIDER
            || trail.entries.len() > MAX_DISCOVERIES
            || trail.entries.iter().any(|page| {
                page.title.trim().is_empty()
                    || page.title.chars().count() > MAX_TITLE_CHARS
                    || page.extract.trim().is_empty()
                    || page.extract.chars().count() > MAX_EXTRACT_CHARS
                    || page.linked_titles.len() > MAX_LINKS
                    || page
                        .linked_titles
                        .iter()
                        .any(|t| t.contains(':') || t.chars().count() > MAX_TITLE_CHARS)
            })
        {
            return Err("Unsupported or malformed Wikipedia trail; original file was kept.".into());
        }
        Ok(trail)
    }
}

fn shorten(s: &str, limit: usize) -> String {
    match s.char_indices().nth(limit) {
        Some((index, _)) => s[..index].to_owned(),
        None => s.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(i: usize) -> Discovery {
        Discovery {
            title: format!("Article {i}"),
            extract: "API extract".into(),
            linked_titles: vec!["Ocean".into(), "File:artefact".into()],
            retrieved_unix: 1,
            arrived_from: None,
        }
    }

    #[test]
    fn bounded_deduplicated_unicode_trail_survives_reopen() {
        let mut trail = Trail::default();
        for i in 0..100 {
            trail.record(page(i));
        }
        let mut newest = page(95);
        newest.extract = "δ".repeat(MAX_EXTRACT_CHARS + 1);
        newest.arrived_from = Some("Article 94".into());
        trail.record(newest);
        let json = serde_json::to_vec(&trail).unwrap();
        let reopen = Trail::decode(&json).unwrap();
        assert_eq!(reopen.entries().len(), MAX_DISCOVERIES);
        assert_eq!(reopen.entries()[0].title, "Article 95");
        assert_eq!(
            reopen.entries()[0].arrived_from.as_deref(),
            Some("Article 94")
        );
        assert_eq!(reopen.entries()[0].linked_titles, ["Ocean"]);
        assert_eq!(
            reopen.entries()[0].extract.chars().count(),
            MAX_EXTRACT_CHARS
        );
    }

    #[test]
    fn a_source_link_and_visit_are_distinct_and_unfetched_nodes_are_omitted() {
        let mut trail = Trail::default();
        let mut first = page(1);
        first.linked_titles = vec![
            "Article_2".into(),
            "Article 2".into(),
            "Unfetched".into(),
            "Article 1".into(),
        ];
        let mut second = page(2);
        second.arrived_from = Some(first.title.clone());
        trail.record(first);
        trail.record(second);
        let edges = trail.connections();
        assert_eq!(
            edges,
            [
                Connection {
                    from: 1,
                    to: 0,
                    kind: ConnectionKind::Journey
                },
                Connection {
                    from: 1,
                    to: 0,
                    kind: ConnectionKind::SourceLink
                },
            ]
        );
        let reopened = Trail::decode(&serde_json::to_vec(&trail).unwrap()).unwrap();
        assert_eq!(reopened.connections(), edges);
    }

    #[test]
    fn rejects_foreign_or_unsupported_history() {
        assert!(Trail::decode(br#"{"schema":1,"provider":"invalid","entries":[]}"#).is_err());
        assert!(
            Trail::decode(br#"{"schema":2,"provider":"en.wikipedia.org","entries":[]}"#).is_err()
        );
    }
}
