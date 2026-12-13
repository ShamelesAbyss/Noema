use crate::web::{KnowledgeWeb, WordState, WordToken};
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Lead {
    pub anchor: Vec2,
    pub page_revision: u64,
    pub expires: f64,
}

impl Lead {
    /// A listener resolves the caller's *position* against the already-open
    /// page. No word, hyperlink, or instruction was carried in the tone.
    pub fn target(self, page: &KnowledgeWeb, origin: Vec2, now: f64) -> Option<&WordToken> {
        if self.page_revision != page.revision
            || !now.is_finite()
            || now >= self.expires
            || !origin.is_finite()
            || !self.anchor.is_finite()
            || origin.distance(self.anchor) > 360.
        {
            return None;
        }
        page.words
            .iter()
            .take(2048)
            .filter(|w| {
                w.state == WordState::InPage
                    && !w.clean_word.is_empty()
                    && w.home_pos.distance_squared(self.anchor) <= 115.0_f32.powi(2)
            })
            .min_by(|a, b| {
                a.home_pos
                    .distance_squared(self.anchor)
                    .total_cmp(&b.home_pos.distance_squared(self.anchor))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_location_resolves_only_to_visible_local_words_on_the_same_page() {
        let mut lex = crate::lexicon::LexiconEngine::new();
        let mut page = KnowledgeWeb::new(&mut lex);
        let anchor = page
            .words
            .iter()
            .find(|w| !w.clean_word.is_empty())
            .unwrap()
            .home_pos;
        let r = Lead {
            anchor,
            page_revision: page.revision,
            expires: 12.,
        };
        let known = r.target(&page, anchor, 10.).unwrap();
        assert_eq!(known.home_pos, anchor);
        assert_eq!(known.state, WordState::InPage);
        assert!(r.target(&page, anchor, 12.).is_none());
        assert!(r.target(&page, anchor + Vec2::new(400., 0.), 11.).is_none());
        page.revision = page.revision.wrapping_add(1);
        assert!(r.target(&page, anchor, 10.).is_none());
    }
}
