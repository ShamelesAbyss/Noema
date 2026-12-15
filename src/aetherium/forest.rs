//! Offline waystones: real cache identities, physical encounters, no fetching.
use super::{as_mq, crystal, halo, line, waymarks::Encounter, Memory, Region, World};
use crate::{individual::IndividualId, trail::Trail, visual::View};
use macroquad::prelude::*;
use noema_core::SplitMix64;

pub const VISIT_RADIUS: f32 = 58.;
pub const VISIT_SECONDS: f32 = 0.65;
const SLOTS: usize = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Cache,
    Uninscribed,
    Capture,
}

#[derive(Clone, Copy, Debug, Default)]
struct Presence {
    visitor: Option<IndividualId>,
    seconds: f32,
    exposure: f32,
    registered: bool,
}

#[derive(Clone, Debug)]
pub struct Stone {
    pub id: u64,
    pub position: Vec2,
    pub title: String,
    kind: Kind,
    exposure: f32,
    surveyor: Option<u64>,
    echo: f32,
    echo_experience: Encounter,
    presence: [Presence; 8],
}

impl Stone {
    pub fn cached(&self) -> bool {
        self.kind == Kind::Cache
    }

    fn tone(&self) -> Color {
        match self.kind {
            Kind::Cache => Color::new(0.52, 0.92, 0.95, 1.),
            Kind::Uninscribed => Color::new(0.49, 0.68, 0.63, 1.),
            Kind::Capture => Color::new(0.76, 0.58, 0.99, 1.),
        }
    }

    fn caption(&self, memory: &Memory) -> &'static str {
        match self.kind {
            Kind::Cache if memory.has_site(self.id) => "LOCAL WIKIPEDIA CACHE  /  surveyed",
            Kind::Cache => "LOCAL WIKIPEDIA CACHE  /  unsurveyed",
            Kind::Uninscribed => "UNINSCRIBED  /  no article attached",
            Kind::Capture => "ILLUSTRATIVE WAYSTONE  /  no source article",
        }
    }
}

/// Deterministic across runs/platforms. The provider is part of the key
/// namespace. Do not case-fold article titles: case can distinguish articles.
fn article_id(title: &str) -> Option<u64> {
    if title.trim().is_empty()
        || title.chars().count() >= crate::trail::MAX_TITLE_CHARS
        || title.chars().any(char::is_control)
    {
        return None;
    }
    Some(
        b"en.wikipedia.org/"
            .iter()
            .chain(title.as_bytes())
            .fold(0xcbf29ce484222325_u64, |hash, byte| {
                let byte = if *byte == b'_' { b' ' } else { *byte };
                (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
            })
            .max(1),
    )
}

#[derive(Default)]
pub struct Forest {
    stones: Vec<Stone>,
    pub selected: Option<u64>,
}

impl Forest {
    pub fn from_trail(world: World, trail: &Trail) -> Self {
        let pages = trail.entries().iter().filter(|p| p.retrieved_unix > 0);
        let mut forest = Self::default();
        for page in pages {
            let Some(id) = article_id(&page.title) else {
                continue;
            };
            forest.push(world, id, &page.title, Kind::Cache);
        }
        if forest.stones.is_empty() {
            for (id, title) in ["Glassroot", "Quiet Lantern", "Ember Fern", "Hollow Prism"]
                .into_iter()
                .enumerate()
            {
                forest.push(world, id as u64 + 1, title, Kind::Uninscribed);
            }
        }
        forest
    }

    fn push(&mut self, world: World, id: u64, title: &str, kind: Kind) {
        if self.stones.len() == SLOTS || self.stones.iter().any(|stone| stone.id == id) {
            return;
        }
        let mut rng = SplitMix64::new(world.seed ^ id);
        let home = as_mq(world.landmark(Region::Forest));
        let heading = rng.range_f32(0., std::f32::consts::TAU);
        let radius = rng.range_f32(132., 515.);
        let direction = Vec2::from_angle(heading);
        let mut position = home + direction * radius;
        // Keep the crystal on dry forest ground for any geography seed,
        // using only this identity (not insertion order) to place it.
        for _ in 0..5 {
            if world.region(noema_core::Vec2::new(position.x, position.y)) == Region::Forest {
                break;
            }
            position = home + (position - home) * 0.7;
        }
        self.stones.push(Stone {
            id,
            position,
            title: title.to_owned(),
            kind,
            exposure: 0.,
            surveyor: None,
            echo: 0.,
            echo_experience: Encounter::Neutral,
            presence: [Presence::default(); 8],
        });
    }

    /// Symmetric synthetic sites for controlled return and renderer studies.
    /// Never used to populate a live habitat.
    pub(crate) fn study_pair(world: World, positions: [Vec2; 2]) -> Self {
        let mut forest = Self::default();
        for (index, position) in positions.into_iter().enumerate() {
            forest.push(
                world,
                index as u64 + 1,
                ["West stone", "East stone"][index],
                Kind::Uninscribed,
            );
            forest.stones[index].position = position;
        }
        forest
    }

    pub fn capture_fixture(world: World) -> Self {
        let mut forest = Self::default();
        for (id, title) in ["The Glass Index", "Archive of Night", "Lantern of Return"]
            .into_iter()
            .enumerate()
        {
            forest.push(world, 3181 + id as u64, title, Kind::Capture);
        }
        forest.selected = Some(3181);
        forest
    }

    pub fn chosen(&self) -> Option<&Stone> {
        self.stones.iter().find(|s| Some(s.id) == self.selected)
    }

    pub fn cached_entry<'a>(&self, trail: &'a Trail) -> Option<&'a crate::trail::Discovery> {
        let stone = self.chosen().filter(|s| s.cached())?;
        trail
            .entries()
            .iter()
            .find(|p| p.retrieved_unix > 0 && p.title == stone.title)
    }

    pub fn next(&mut self) -> Option<Vec2> {
        let index = self
            .stones
            .iter()
            .position(|s| Some(s.id) == self.selected)
            .map_or(0, |i| (i + 1) % self.stones.len());
        let hit = self.stones.get(index)?;
        self.selected = Some(hit.id);
        Some(hit.position)
    }

    pub fn select_near(&mut self, pos: Vec2, max_distance: f32) -> Option<Vec2> {
        let hit = self
            .stones
            .iter()
            .map(|s| (s, s.position.distance_squared(pos)))
            .filter(|(_, distance)| *distance < max_distance.powi(2))
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.id.cmp(&b.0.id)))?
            .0;
        self.selected = Some(hit.id);
        Some(hit.position)
    }

    /// Calls the host only on a newly recorded physical survey, never on camera proximity.
    pub fn observe(
        &mut self,
        heads: &[(u64, Vec2)],
        dt: f32,
        memory: &mut Memory,
        mut on_survey: impl FnMut(u64, &Stone),
    ) -> usize {
        if !dt.is_finite() || dt <= 0. {
            return 0;
        }
        let dt = dt.min(0.04);
        let nearby = |id, position: Vec2| {
            heads
                .iter()
                .any(|(who, p)| *who == id && p.distance_squared(position) <= VISIT_RADIUS.powi(2))
        };
        let mut discoveries = 0;
        for site in &mut self.stones {
            site.echo = (site.echo - dt).max(0.);
            if !site.cached() || memory.has_site(site.id) {
                continue;
            }
            // Keep the original visitor when they remain in range. Different
            // companions cannot stitch several brief contacts into one survey.
            if !site.surveyor.is_some_and(|id| nearby(id, site.position)) {
                site.exposure = 0.;
                site.surveyor = heads
                    .iter()
                    .filter_map(|(id, p)| {
                        let d = p.distance_squared(site.position);
                        (d <= VISIT_RADIUS.powi(2)).then_some((*id, d))
                    })
                    .min_by(|(a, x), (b, y)| x.total_cmp(y).then_with(|| a.cmp(b)))
                    .map(|(id, _)| id);
            }
            if let Some(id) = site.surveyor {
                site.exposure += dt;
                if site.exposure >= VISIT_SECONDS && memory.record_site(site.id) {
                    discoveries += 1;
                    site.echo = 1.;
                    site.echo_experience = Encounter::Neutral;
                    on_survey(id, site);
                }
            }
        }
        discoveries
    }

    pub fn landmark(&self, id: u64) -> Option<Vec2> {
        self.stones
            .iter()
            .find(|s| s.id == id && s.kind != Kind::Capture)
            .map(|s| s.position)
    }

    pub fn visit(
        &mut self,
        heads: &[(IndividualId, Vec2)],
        dt: f32,
        memory: &mut Memory,
        mut witnessed: impl FnMut(IndividualId, &Stone, u16),
    ) {
        self.visit_with_field(
            heads,
            dt,
            memory,
            |_, _| 0.,
            |id, stone, n, _| witnessed(id, stone, n),
        );
    }

    pub(crate) fn visit_with_field(
        &mut self,
        heads: &[(IndividualId, Vec2)],
        dt: f32,
        memory: &mut Memory,
        sample: impl Fn(IndividualId, Vec2) -> f32,
        mut witnessed: impl FnMut(IndividualId, &Stone, u16, Encounter),
    ) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        for site in self.stones.iter_mut().filter(|s| s.kind != Kind::Capture) {
            let within = |position: Vec2, radius: f32| {
                position.distance_squared(site.position) <= radius * radius
            };
            // Preserve dwell during list reordering. Only a true exit from a
            // small hysteresis ring rearms an already registered visit.
            for presence in &mut site.presence {
                if let Some(id) = presence.visitor {
                    let outer = if presence.registered {
                        VISIT_RADIUS + 24.
                    } else {
                        VISIT_RADIUS
                    };
                    if !heads
                        .iter()
                        .any(|(who, head)| *who == id && within(*head, outer))
                    {
                        *presence = Presence::default();
                    }
                }
            }
            let mut echoed = false;
            for &(id, head) in heads {
                if !id.valid() || !within(head, VISIT_RADIUS) {
                    continue;
                }
                let index = site
                    .presence
                    .iter()
                    .position(|p| p.visitor == Some(id))
                    .or_else(|| site.presence.iter().position(|p| p.visitor.is_none()));
                let Some(index) = index else { continue };
                let presence = &mut site.presence[index];
                presence.visitor = Some(id);
                if !presence.registered {
                    let step = dt.min(0.04);
                    let exposure = sample(id, head);
                    presence.exposure += if exposure.is_finite() {
                        exposure.clamp(-1., 1.) * step
                    } else {
                        0.
                    };
                    presence.seconds += step;
                    if presence.seconds >= VISIT_SECONDS {
                        presence.registered = true;
                        let experience =
                            Encounter::from_exposure(presence.exposure / presence.seconds);
                        let visits = memory.waymarks.record(id, site.id, experience);
                        // Cached stones already ring on the first shared survey.
                        // Natural stones and personal returns have their own pulse.
                        if !echoed && (!site.cached() || visits > 1) {
                            site.echo = 1.;
                            site.echo_experience = experience;
                            echoed = true;
                        }
                        witnessed(id, site, visits, experience);
                    }
                }
            }
        }
    }

    pub fn draw(&self, view: View, time: f32, memory: &Memory) {
        for site in &self.stones {
            let p = site.position;
            if !view.around(p, 122.) {
                continue;
            }
            let selected = Some(site.id) == self.selected;
            let pulse = 0.67 + 0.26 * (time * 1.8 + (site.id % 541) as f32).sin();
            let hot = memory.has_site(site.id) || selected;
            let color = site.tone();
            let strength = if hot { 1.6 } else { 0.93 };
            let tint = |a| Color { a, ..color };
            if view.scale < 0.30 {
                draw_circle(p.x, p.y, 12., tint(0.66));
                continue;
            }
            halo(p, 93., color, 0.52 * pulse * strength);
            if site.echo > 0. {
                let radius = 78. + (1. - site.echo) * 37.;
                // Encode measured ease/strain with both hue and geometry.
                // Keep the familiar envelope and same draw-call budget.
                let (edges, echo_color) = match site.echo_experience {
                    Encounter::Ease => (8, Color::new(0.73, 0.64, 0.99, 1.)),
                    Encounter::Strain => (3, Color::new(1., 0.69, 0.44, 1.)),
                    Encounter::Neutral => (5, color),
                };
                draw_poly_lines(
                    p.x,
                    p.y,
                    edges,
                    radius,
                    -90.,
                    1.8,
                    Color {
                        a: site.echo * 0.77,
                        ..echo_color
                    },
                );
            }
            for i in 0..5 {
                let angle = i as f32 * std::f32::consts::TAU / 5. - 1.57;
                let tail = p + Vec2::from_angle(angle) * 53.;
                line(p.lerp(tail, 0.68), tail, 1.7, tint(0.4 * pulse));
                crystal(
                    p.lerp(tail, 0.29),
                    35. + 8. * (i % 2) as f32,
                    angle,
                    color,
                    pulse * strength,
                    view.scale > 0.55,
                );
            }
            let crown = p + vec2(0., 10.);
            crystal(crown, 82., -1.57, color, 1.42 * strength, true);
            if view.scale > 0.60 {
                for j in 0..4 {
                    let height = (12. + j as f32 * 13.) * (0.95 + 0.05 * pulse);
                    let center = crown - vec2(0., height);
                    let half = 9.8 - j as f32 * 1.9;
                    let inset = half * (time.mul_add(0.65, j as f32).sin() * 0.22);
                    line(
                        center - vec2(half, 0.),
                        center + vec2(inset, -4.),
                        0.8,
                        tint(0.57),
                    );
                    line(
                        center + vec2(inset, -4.),
                        center + vec2(half, 0.),
                        0.8,
                        tint(0.57),
                    );
                    line(
                        center + vec2(half, 0.),
                        center - vec2(inset, -3.),
                        0.8,
                        tint(0.37),
                    );
                    line(
                        center - vec2(inset, -3.),
                        center - vec2(half, 0.),
                        0.8,
                        tint(0.37),
                    );
                    draw_circle(center.x + inset, center.y - 4., 1.2, tint(0.72 * pulse));
                }
            }
            draw_poly_lines(p.x, p.y, 5, 64., -90., 1.7, tint(0.65 * pulse));
            if hot {
                draw_poly_lines(p.x, p.y, 5, 75., -90., 1., tint(0.46 * pulse));
                for i in 0..10 {
                    let theta = (i as f32 * 36. - 90.).to_radians();
                    let radial = Vec2::from_angle(theta);
                    let end = p + radial * (91. + 4. * pulse);
                    line(p + radial * 77., end, 0.9, tint(0.53 * pulse));
                    draw_poly(end.x, end.y, 4, 1.8, theta.to_degrees(), tint(0.68));
                }
            }
        }
    }

    /// Screen-space readings remain legible independently of terrain zoom.
    pub fn card(&self, viewport: Vec2, memory: &Memory, focus: Option<IndividualId>) {
        let Some(stone) = self.chosen() else { return };
        let width = (viewport.x - 32.).clamp(100., 410.);
        let x = viewport.x - width - 16.;
        let y = (viewport.y - 112.).max(82.);
        let tint = stone.tone();
        draw_rectangle(x, y, width, 94., Color::new(0.016, 0.034, 0.05, 0.94));
        draw_line(x, y, x + width, y, 2., tint);
        let mut title: String = stone.title.chars().take(90).collect();
        let mut clipped = stone.title.chars().count() > 90;
        while measure_text(&title, None, 23, 1.).width > width - 45. && !title.is_empty() {
            title.pop();
            clipped = true;
        }
        if clipped {
            title.push_str("...");
        }
        let step = if stone.cached() && memory.has_site(stone.id) {
            "Enter: read cached article  /  PgDn: next"
        } else {
            "Enter: guide companion  /  PgDn: next"
        };
        let font = (width / 27.).clamp(7., 15.);
        let visits = focus.map_or(0, |id| memory.waymarks.visits(id, stone.id));
        if visits == 0 {
            draw_text(stone.caption(memory), x + 13., y + 21., font, tint);
        } else {
            let label = format!(
                "{} • {} visit{}{}",
                stone.caption(memory),
                visits,
                if visits == 1 { "" } else { "s" },
                match focus.map_or(0, |id| memory.waymarks.imprint(id, stone.id)) {
                    n if n > 0 => " • learned ease",
                    n if n < 0 => " • learned strain",
                    _ => "",
                }
            );
            let fit = font.min((width - 26.) / (label.chars().count() as f32 * 0.52));
            draw_text(label, x + 13., y + 21., fit, tint);
        }
        draw_text(&title, x + 13., y + 52., 23., WHITE);
        draw_text(step, x + 13., y + 76., font, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trail::Discovery;

    fn page(title: &str, stamp: u64) -> Discovery {
        Discovery {
            title: title.into(),
            extract: "Synthetic unit test entry.".into(),
            linked_titles: vec![],
            retrieved_unix: stamp,
            arrived_from: None,
        }
    }

    #[test]
    fn natural_landmark_remembers_each_visitor_and_requires_a_real_exit() {
        let mut f = Forest::from_trail(World::new(32), &Trail::default());
        let (site, p) = (f.stones[0].id, f.stones[0].position);
        let (a, b) = (IndividualId::fresh(), IndividualId::fresh());
        let mut m = Memory::default();
        for _ in 0..80 {
            f.visit(&[(a, p), (b, p)], 0.04, &mut m, |_, _, _| {});
        }
        assert_eq!(m.waymarks.visits(a, site), 1);
        assert_eq!(m.waymarks.visits(b, site), 1);
        assert!(!m.has_site(site)); // An uninscribed stone never becomes a Wikipedia cache.
        f.visit(
            &[(a, p + vec2(0., VISIT_RADIUS + 10.)), (b, p)],
            0.04,
            &mut m,
            |_, _, _| {},
        );
        for _ in 0..20 {
            f.visit(&[(b, p), (a, p)], 0.04, &mut m, |_, _, _| {});
        }
        assert_eq!(m.waymarks.visits(a, site), 1);
        f.visit(
            &[(b, p), (a, p + vec2(0., VISIT_RADIUS + 25.))],
            0.04,
            &mut m,
            |_, _, _| {},
        );
        for _ in 0..20 {
            f.visit(&[(a, p), (b, p)], 0.04, &mut m, |_, _, _| {});
        }
        assert_eq!(m.waymarks.visits(a, site), 2);
        assert_eq!(m.waymarks.visits(b, site), 1);
    }

    #[test]
    fn a_real_current_can_leave_opposite_imprints_at_one_stone() {
        use noema_core::aetherium::shelter::{MotionField, Shelters};
        let world = World::new(32);
        let shelters = Shelters::new(world);
        let mut forest = Forest::default();
        forest.push(world, 71, "Controlled river fixture", Kind::Uninscribed);
        let p = as_mq(world.landmark(Region::River));
        forest.stones[0].position = p;
        let (calm, bold) = (IndividualId::fresh(), IndividualId::fresh());
        let visitors = [(calm, p), (bold, p)];
        let mut memory = Memory::default();
        let mut learned = Vec::new();
        for _ in 0..32 {
            forest.visit_with_field(
                &visitors,
                0.025,
                &mut memory,
                |id, at| {
                    let sample = MotionField::sample(
                        world,
                        &shelters,
                        crate::creature::to_core(at),
                        0.,
                        true,
                    );
                    let (contemplation, boldness) = if id == calm { (1., 0.) } else { (0., 1.) };
                    Encounter::sensation(
                        sample.shade,
                        sample.flow.length(),
                        contemplation,
                        boldness,
                    )
                },
                |id, stone, n, e| learned.push((id, stone.id, n, e)),
            );
        }
        assert_eq!(
            learned,
            [
                (calm, 71, 1, Encounter::Strain),
                (bold, 71, 1, Encounter::Ease)
            ]
        );
        assert_eq!(memory.waymarks.imprint(calm, 71), -1);
        assert_eq!(memory.waymarks.imprint(bold, 71), 1);
    }

    #[test]
    fn survey_note_belongs_to_one_continuous_visitor_and_fires_once() {
        let mut trail = Trail::default();
        trail.record(page("Glass", 5));
        let mut f = Forest::from_trail(World::new(42), &trail);
        let p = f.stones[0].position;
        let expected = f.stones[0].id;
        let mut m = Memory::default();
        let mut heard = Vec::new();
        for _ in 0..12 {
            f.observe(&[(42, p)], 0.04, &mut m, |id, site| {
                heard.push((id, site.id))
            });
        }
        for _ in 0..12 {
            f.observe(&[(8, p), (7, p)], 0.04, &mut m, |id, site| {
                heard.push((id, site.id))
            });
        }
        assert!(heard.is_empty());
        for _ in 0..50 {
            f.observe(&[(8, p), (7, p)], 0.04, &mut m, |id, site| {
                heard.push((id, site.id))
            });
        }
        assert_eq!(heard, [(7, expected)]);
        assert!(m.has_site(expected));
    }

    #[test]
    fn positions_ignore_cache_order_and_exclude_uncertain_provenance() {
        let world = World::new(42);
        let mut trail = Trail::default();
        trail.record(page("Data Lake", 5));
        trail.record(page("Cache Unit Zero", 0));
        trail.record(page(&"a".repeat(crate::trail::MAX_TITLE_CHARS), 1));
        let forest = Forest::from_trail(world, &trail);
        assert_eq!(forest.stones.len(), 1);
        let first = &forest.stones[0];
        trail.record(page("Café", 9));
        let mut next = Forest::from_trail(world, &trail);
        assert_eq!(next.stones[1].position, first.position);
        assert_eq!(next.stones[1].id, article_id("Data_Lake").unwrap());
        for stone in &next.stones {
            assert_eq!(
                world.region(noema_core::Vec2::new(stone.position.x, stone.position.y)),
                Region::Forest
            );
        }
        assert_eq!(next.select_near(first.position, 0.1), Some(first.position));
        assert_eq!(next.cached_entry(&trail).unwrap().title, "Data Lake");
        assert_ne!(
            Forest::from_trail(World::new(43), &trail).stones[1].position,
            first.position
        );
    }

    #[test]
    fn intact_contact_is_required_and_cached_open_is_an_explicit_action() {
        let world = World::new(42);
        let mut trail = Trail::default();
        trail.record(page("Data Lake", 5));
        let mut forest = Forest::from_trail(world, &trail);
        assert!(forest.cached_entry(&trail).is_none());
        let p = forest.next().unwrap();
        let mut m = Memory::default();
        for _ in 0..100 {
            assert_eq!(
                forest.observe(
                    &[(7, p + vec2(0., VISIT_RADIUS + 1.))],
                    0.04,
                    &mut m,
                    |_, _| {}
                ),
                0
            );
        }
        assert_eq!(forest.observe(&[(7, p)], 1000., &mut m, |_, _| {}), 0);
        forest.observe(&[], 0.04, &mut m, |_, _| {});
        assert_eq!(
            (0..16)
                .map(|_| forest.observe(&[(7, p)], 0.04, &mut m, |_, _| {}))
                .sum::<usize>(),
            0
        );
        assert_eq!(forest.observe(&[(7, p)], 0.04, &mut m, |_, _| {}), 1);
        let reopened: Memory = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(reopened.has_site(article_id("Data Lake").unwrap()));
        assert_eq!(forest.observe(&[(7, p)], 0.04, &mut m, |_, _| {}), 0);
        let mut fixture = Forest::capture_fixture(world);
        assert!(fixture.cached_entry(&trail).is_none());
        assert_eq!(
            (0..100)
                .map(|_| fixture.observe(
                    &[(7, fixture.stones[0].position)],
                    0.04,
                    &mut m,
                    |_, _| {}
                ))
                .sum::<usize>(),
            0
        );
    }
}
