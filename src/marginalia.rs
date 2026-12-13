//! Session-local route learning. The reward is a nearby, in-page word the
//! specimen has not already harvested or surveyed, not a synthetic keyword.
use crate::web::{KnowledgeWeb, WordState, WordStyle};
use macroquad::prelude::Vec2;

const VISITED_CAPACITY: usize = 24;
const MAX_PROBE_DISTANCE: f32 = 420.;
const REACH: f32 = 54.;

#[derive(Clone, Copy, Debug)]
struct Survey {
    token: usize,
    lane: usize,
    started: f64,
}

#[derive(Debug)]
pub(crate) struct Marginalia {
    revision: Option<u64>,
    values: [f32; 2],
    observed: [u16; 2],
    pending: Option<Survey>,
    visited: [Option<usize>; VISITED_CAPACITY],
    next: usize,
}

impl Default for Marginalia {
    fn default() -> Self {
        Self {
            revision: None,
            values: [0.; 2],
            observed: [0; 2],
            pending: None,
            visited: [None; VISITED_CAPACITY],
            next: 0,
        }
    }
}

impl Marginalia {
    fn page(&mut self, revision: u64) {
        if self.revision != Some(revision) {
            *self = Self {
                revision: Some(revision),
                ..Default::default()
            };
        }
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }

    fn lane(head: Vec2, target: Vec2) -> Option<usize> {
        let dx = target.x - head.x;
        (dx.is_finite() && dx.abs() >= 36.).then_some(usize::from(dx > 0.))
    }

    pub(crate) fn choose(
        &mut self,
        page: &KnowledgeWeb,
        head: Vec2,
        suggested: Vec2,
        start: usize,
        age: f64,
        probe_without_bias: bool,
    ) -> Option<Vec2> {
        self.page(page.revision);
        self.cancel();
        let len = page.words.len();
        let rank = |i: usize| {
            let w = &page.words[i];
            let bias = Self::lane(head, w.home_pos).map_or(0., |lane| self.values[lane]);
            w.home_pos.distance(suggested) - if probe_without_bias { 0. } else { bias * 72. }
        };
        let i = (0..len.min(96))
            .map(|i| (start % len + i) % len)
            .filter(|&i| {
                let w = &page.words[i];
                w.state == WordState::InPage
                    && w.style != WordStyle::SectionHeader
                    && w.clean_word.len() >= 4
                    && w.home_pos.is_finite()
                    && !self.visited.contains(&Some(i))
                    && w.home_pos.distance(head) <= MAX_PROBE_DISTANCE
            })
            .min_by(|&a, &b| rank(a).total_cmp(&rank(b)))?;
        let target = page.words[i].home_pos;
        if let Some(lane) = Self::lane(head, target) {
            self.pending = Some(Survey {
                token: i,
                lane,
                started: age,
            });
        }
        Some(target)
    }

    pub(crate) fn observe(&mut self, page: &KnowledgeWeb, head: Vec2, age: f64, known: &[String]) {
        self.page(page.revision);
        let Some(s) = self.pending else { return };
        let Some(w) = page.words.get(s.token) else {
            self.cancel();
            return;
        };
        if !(0. ..=8.).contains(&(age - s.started)) {
            self.cancel();
            return;
        }
        if !head.is_finite() || head.distance(w.home_pos) > REACH {
            return;
        }
        self.cancel();
        if self.visited.contains(&Some(s.token)) {
            return;
        }
        self.visited[self.next] = Some(s.token);
        self.next = (self.next + 1) % VISITED_CAPACITY;
        let fresh = w.state == WordState::InPage
            && !known.iter().any(|x| x.eq_ignore_ascii_case(&w.clean_word));
        let outcome = if fresh { 1. } else { -1. };
        self.values[s.lane] = self.values[s.lane] * 0.70 + outcome * 0.30;
        self.observed[s.lane] = self.observed[s.lane].saturating_add(1);
    }

    pub(crate) fn samples(&self) -> [u16; 2] {
        self.observed
    }
}

pub(crate) fn capture(out: &std::path::Path) {
    use crate::lexicon::LexiconEngine;
    let mut lex = LexiconEngine::new();
    let mut page = KnowledgeWeb::new(&mut lex);
    page.load_full_wiki_text(
        "Synthetic survey",
        "A measured synthetic habitat for a controlled route survey.",
        Vec::new(),
        &mut lex,
    );
    let token = page
        .words
        .iter()
        .find(|w| !w.clean_word.is_empty())
        .unwrap()
        .clone();
    page.words = (0..18)
        .map(|i| {
            let mut w = token.clone();
            let side = i % 2;
            let y = if i < 2 {
                0.
            } else {
                80. + (i / 2) as f32 * 19.
            };
            let x = if side == 0 { -120. } else { 130. };
            w.pos = Vec2::new(x, y);
            w.home_pos = w.pos;
            w.clean_word = format!("surveyword{i}");
            w.text = w.clean_word.clone();
            w.style = WordStyle::BodyText;
            w.state = WordState::InPage;
            w
        })
        .collect();
    let origin = Vec2::ZERO;
    let choose = |m: &mut Marginalia, page: &KnowledgeWeb, unbiased| {
        let lane = m.choose(page, origin, origin, 0, 0., unbiased).unwrap().x;
        if lane < 0. {
            "west"
        } else {
            "east"
        }
    };
    let mut trial = Marginalia::default();
    let neutral = choose(&mut trial, &page, true);
    trial.cancel();
    let drive = |m: &mut Marginalia, i: usize, tracked: bool, arrive: bool| {
        let w = &page.words[i];
        let age = i as f64;
        assert_eq!(
            m.choose(&page, origin, w.home_pos, i, age, true),
            Some(w.home_pos)
        );
        let known: Vec<_> = tracked
            .then(|| w.clean_word.to_ascii_uppercase())
            .into_iter()
            .collect();
        m.observe(
            &page,
            if arrive { w.home_pos } else { origin },
            age + 1.,
            &known,
        );
    };
    drive(&mut trial, 3, false, false);
    let distant = trial.samples();
    trial.cancel();
    assert_eq!(trial.samples(), [0, 0]);

    // The best offered route changes after the same organism experiences a
    // reversal in which lane contains unharvested words. It is not told this.
    for i in 2..10 {
        drive(&mut trial, i, i % 2 == 0, true);
    }
    let after_first = choose(&mut trial, &page, false);
    let no_learning = choose(&mut trial, &page, true);
    for i in 10..18 {
        drive(&mut trial, i, i % 2 == 1, true);
    }
    let after_reversal = choose(&mut trial, &page, false);
    let observed = trial.samples();
    page.revision = page.revision.wrapping_add(1);
    let new_page = choose(&mut trial, &page, false);
    assert_eq!(
        [neutral, after_first, no_learning, after_reversal, new_page],
        ["west", "east", "west", "west", "west"]
    );
    assert_eq!(observed, [8, 8]);
    assert_eq!(trial.samples(), [0, 0]);
    let report = serde_json::json!({
        "schema":"noema.marginalia.v1",
        "neutral":neutral,"after_first":after_first,"no_learning":no_learning,
        "after_reversal":after_reversal,"new_page":new_page,
        "observed":observed,"not_reached_observations":distant,
        "new_page_observations":trial.samples(),
        "scope":"staged arrivals and held-out route choice, not a free-roaming success rate"
    });
    std::fs::write(
        out.join("symphony-marginalia.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lane_defaults_and_page_change_discard_pending_and_old_context() {
        assert_eq!(Marginalia::lane(Vec2::ZERO, Vec2::new(10., 400.)), None);
        assert_eq!(Marginalia::lane(Vec2::ZERO, Vec2::new(-100., 5.)), Some(0));
        assert_eq!(Marginalia::lane(Vec2::ZERO, Vec2::new(100., 5.)), Some(1));
        let mut m = Marginalia {
            revision: Some(5),
            values: [1., -1.],
            observed: [1, 2],
            ..Default::default()
        };
        m.page(5);
        assert_eq!(m.samples(), [1, 2]);
        m.page(6);
        assert_eq!(m.samples(), [0, 0]);
        assert_eq!(m.values, [0., 0.]);
    }
}
