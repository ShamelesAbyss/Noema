//! Session-local route learning. The reward is a nearby, in-page word the
//! specimen has not already harvested or surveyed, not a synthetic keyword.
use crate::individual::IndividualId;
use crate::web::{KnowledgeWeb, WordState, WordStyle};
use macroquad::prelude::Vec2;

const VISITED_CAPACITY: usize = 24;
const MAX_PROBE_DISTANCE: f32 = 420.;
const REACH: f32 = 54.;
const SURVEY_SECONDS: f64 = 8.;
const LOCAL_RANGE: f32 = 260.;

#[derive(Clone, Copy)]
pub(crate) struct Claim {
    owner: IndividualId,
    revision: u64,
    token: usize,
    head: Vec2,
}

#[derive(Clone, Copy)]
pub(crate) struct Neighbors<'a> {
    pub(crate) owner: IndividualId,
    pub(crate) claims: &'a [Option<Claim>],
}

impl Neighbors<'_> {
    pub(crate) fn reserved(
        self,
        revision: u64,
        token: usize,
        head: Vec2,
        earlier_only: bool,
    ) -> bool {
        self.claims.iter().flatten().any(|p| {
            p.owner != self.owner
                && (!earlier_only || p.owner < self.owner)
                && p.revision == revision
                && p.token == token
                && p.head.distance(head) <= LOCAL_RANGE
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Survey {
    token: usize,
    lane: usize,
    started: f64,
    search_start: usize,
    unbiased: bool,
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

    pub(crate) fn claim(
        &self,
        page: &KnowledgeWeb,
        head: Vec2,
        age: f64,
        owner: IndividualId,
    ) -> Option<Claim> {
        let pending = self.pending?;
        let word = page.words.get(pending.token)?;
        (self.revision == Some(page.revision)
            && (0. ..=SURVEY_SECONDS).contains(&(age - pending.started))
            && word.state == WordState::InPage
            && head.is_finite())
        .then_some(Claim {
            owner,
            revision: page.revision,
            token: pending.token,
            head,
        })
    }

    pub(crate) fn contested(
        &self,
        page: &KnowledgeWeb,
        head: Vec2,
        age: f64,
        neighbors: Neighbors<'_>,
    ) -> bool {
        self.claim(page, head, age, neighbors.owner)
            .is_some_and(|p| neighbors.reserved(page.revision, p.token, head, true))
    }

    pub(crate) fn yield_duplicate(
        &mut self,
        page: &KnowledgeWeb,
        head: Vec2,
        target: Vec2,
        age: f64,
        near: Neighbors<'_>,
    ) -> Option<Vec2> {
        let original = self.pending?;
        if !self.contested(page, head, age, near) {
            return None;
        }
        Some(
            self.choose(
                page,
                head,
                target,
                original.search_start,
                age,
                original.unbiased,
                Some(near),
            )
            .unwrap_or(head),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn choose(
        &mut self,
        page: &KnowledgeWeb,
        head: Vec2,
        suggested: Vec2,
        start: usize,
        age: f64,
        probe_without_bias: bool,
        neighbors: Option<Neighbors<'_>>,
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
                    && !neighbors.is_some_and(|near| near.reserved(page.revision, i, head, false))
                    && w.home_pos.distance(head) <= MAX_PROBE_DISTANCE
            })
            .min_by(|&a, &b| rank(a).total_cmp(&rank(b)))?;
        let target = page.words[i].home_pos;
        if let Some(lane) = Self::lane(head, target) {
            self.pending = Some(Survey {
                token: i,
                lane,
                started: age,
                search_start: start,
                unbiased: probe_without_bias,
            });
        }
        Some(target)
    }

    pub(crate) fn observe(
        &mut self,
        page: &KnowledgeWeb,
        head: Vec2,
        age: f64,
        known: &[String],
    ) -> Option<usize> {
        self.page(page.revision);
        let s = self.pending?;
        let Some(w) = page.words.get(s.token) else {
            self.cancel();
            return None;
        };
        if !(0. ..=SURVEY_SECONDS).contains(&(age - s.started)) {
            self.cancel();
            return None;
        }
        if !head.is_finite() || head.distance(w.home_pos) > REACH {
            return None;
        }
        self.cancel();
        if self.visited.contains(&Some(s.token)) {
            return None;
        }
        self.visited[self.next] = Some(s.token);
        self.next = (self.next + 1) % VISITED_CAPACITY;
        let fresh = w.state == WordState::InPage
            && !known.iter().any(|x| x.eq_ignore_ascii_case(&w.clean_word));
        let outcome = if fresh { 1. } else { -1. };
        self.values[s.lane] = self.values[s.lane] * 0.70 + outcome * 0.30;
        self.observed[s.lane] = self.observed[s.lane].saturating_add(1);
        (w.state == WordState::InPage).then_some(s.token)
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
        let lane = m
            .choose(page, origin, origin, 0, 0., unbiased, None)
            .unwrap()
            .x;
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
            m.choose(&page, origin, w.home_pos, i, age, true, None),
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

/// Same route selection, claim arbitration, and observed arrivals as the
/// desktop loop, with scripted travel so it measures coverage, not locomotion.
pub(crate) fn capture_counterpoint(out: &std::path::Path) {
    use crate::lexicon::LexiconEngine;
    let ids: [IndividualId; 2] =
        [[1; 16], [2; 16]].map(|bytes| serde_json::from_value(serde_json::json!(bytes)).unwrap());
    let mut lex = LexiconEngine::new();
    let mut page = KnowledgeWeb::new(&mut lex);
    page.load_full_wiki_text(
        "Synthetic paired survey",
        "Inspect two independent landmarks.",
        Vec::new(),
        &mut lex,
    );
    let mut west = page
        .words
        .iter()
        .find(|w| !w.clean_word.is_empty())
        .unwrap()
        .clone();
    west.home_pos = Vec2::new(-140., 0.);
    west.pos = west.home_pos;
    west.clean_word = "westward".into();
    west.style = WordStyle::BodyText;
    west.state = WordState::InPage;
    let mut east = west.clone();
    east.home_pos.x = 140.;
    east.pos = east.home_pos;
    east.clean_word = "eastward".into();
    page.words = vec![west, east];
    let origin = Vec2::ZERO;
    let trial = |coordination: bool, order: [usize; 2], separation: f32| {
        let mut surveys: [Marginalia; 2] = Default::default();
        let heads = [origin, Vec2::new(0., separation)];
        let mut targets = [origin; 2];
        for i in order {
            targets[i] = surveys[i]
                .choose(&page, heads[i], page.words[0].home_pos, 0, 0., true, None)
                .unwrap();
        }
        let claims = order.map(|i| surveys[i].claim(&page, heads[i], 0.25, ids[i]));
        let mut completed = [None; 2];
        for i in order {
            if coordination {
                let near = Neighbors {
                    owner: ids[i],
                    claims: &claims,
                };
                if let Some(new) =
                    surveys[i].yield_duplicate(&page, heads[i], targets[i], 0.25, near)
                {
                    targets[i] = new;
                }
            }
            assert_eq!(surveys[i].observe(&page, heads[i], 0.5, &[]), None);
            completed[i] = surveys[i].observe(&page, targets[i], 2., &[]);
            assert_eq!(surveys[i].observe(&page, targets[i], 2.5, &[]), None);
        }
        completed
    };
    let shared = trial(true, [0, 1], 30.);
    let reversed = trial(true, [1, 0], 30.);
    let unshared = trial(false, [0, 1], 30.);
    let distant = trial(true, [0, 1], 300.);
    assert_eq!(shared, [Some(0), Some(1)]);
    assert_eq!(reversed, shared);
    assert_eq!(unshared, [Some(0), Some(0)]);
    assert_eq!(distant, unshared);

    let mut owner = Marginalia::default();
    let west = page.words[0].home_pos;
    owner
        .choose(&page, origin, west, 0, 0., true, None)
        .unwrap();
    let visible_claim = owner.claim(&page, origin, 1., ids[0]);
    let active = visible_claim.is_some();
    let claims = [visible_claim];
    let mut late = Marginalia::default();
    let late_yields = late.choose(
        &page,
        origin,
        west,
        0,
        1.,
        true,
        Some(Neighbors {
            owner: ids[1],
            claims: &claims,
        }),
    ) == Some(page.words[1].home_pos);
    assert!(late_yields);
    let expired = owner.claim(&page, origin, 8.01, ids[0]).is_none();
    page.revision = page.revision.wrapping_add(1);
    let other_page = owner.claim(&page, origin, 1., ids[0]).is_none();
    owner
        .choose(&page, origin, west, 0, 0., true, None)
        .unwrap();
    page.words[0].state = WordState::Tethered {
        crawler_id: 0,
        limb_idx: 0,
    };
    let unavailable = owner.claim(&page, origin, 1., ids[0]).is_none();
    page.words[0].state = WordState::InPage;
    owner.cancel();
    let cancelled = owner.claim(&page, origin, 1., ids[0]).is_none();
    assert!(active && expired && other_page && unavailable && cancelled);
    let report = serde_json::json!({
        "schema":"noema.counterpoint.v1",
        "shared":shared,"reversed":reversed,"unshared":unshared,"distant":distant,
        "late_yields":late_yields, "expired_released":expired,"page_change_released":other_page,
        "unavailable_released":unavailable,"cancelled_released":cancelled,
        "scope":"staged travel, real route and arrival logic; not a locomotion or emergent-language test"
    });
    std::fs::write(
        out.join("symphony-counterpoint.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_coverage_and_claim_controls() {
        let dir = std::env::temp_dir().join(format!(
            "noema-counterpoint-{}-{}",
            std::process::id(),
            IndividualId::fresh().short()
        ));
        std::fs::create_dir(&dir).unwrap();
        capture_counterpoint(&dir);
        std::fs::remove_file(dir.join("symphony-counterpoint.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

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
