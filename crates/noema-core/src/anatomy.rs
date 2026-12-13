use crate::expression::{socket_shift, Expression, Suture};
use crate::genome::{BodyTopology, ChamberGeometry, Genome, LocomotionStyle, SymmetryMode};
use crate::morph::AppendageClass;
use crate::rng::SplitMix64;
use crate::vec2::Vec2;
use std::collections::VecDeque;

const MAX_TRAIL_SAMPLES: usize = 18;

/// Derive development from an existing profile field: no DNA or save migration.
/// Highly dependent distal organs keep proportionally more of their final size dormant.
fn expression(growth: f32, branch: u8, regulation: u8) -> f32 {
    let maturity = if growth.is_finite() {
        ((growth - 1.0) / 0.38).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let delay = (0.12 * f32::from(branch.min(4)) + 0.22 * f32::from(regulation) / 255.0).min(0.7);
    let t = ((maturity - delay) / (1.0 - delay)).clamp(0.0, 1.0);
    let reveal = t * t * (3.0 - 2.0 * t);
    0.72 + 0.28 * reveal
}

#[derive(Clone, Debug)]
pub struct BodyNode {
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub width: f32,
    pub length: f32,
    pub style: ChamberGeometry,
    pub excite: f32,
    pub pitch_idx: usize,
    pub parent_idx: Option<usize>,
    pub branch_level: u8,
    pub local_offset: Vec2,
    pub local_angle: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Strut,
    Tendon,
    Filament,
}

#[derive(Clone, Debug)]
pub struct ElasticLink {
    pub a: usize,
    pub b: usize,
    pub rest_len: f32,
    pub stiffness: f32,
    pub kind: LinkKind,
}

#[derive(Clone, Debug)]
pub struct ArticulatedLimb {
    pub node_idx: usize,
    pub side: f32,
    pub base_angle: f32,
    pub hip_pos: Vec2,
    pub knee_pos: Vec2,
    pub ankle_pos: Vec2,
    pub foot_pos: Vec2,
    pub step_start: Vec2,
    pub step_target: Vec2,
    pub step_prog: f32,
    pub is_stepping: bool,
    pub rest_reach: f32,
    pub rest_forward: f32,
    pub joint_shape: u8,
    pub three_segment: bool,
    pub excite_knee: f32,
    pub excite_ankle: f32,
    pub excite_foot: f32,
    pub touch_offset: Vec2,
    pub pitch_idx: usize,
    pub tethered_word_id: Option<usize>,
    pub tether_timer: f32,
}

#[derive(Clone, Debug)]
pub struct TendrilNode {
    pub pos: Vec2,
    pub vel: Vec2,
    pub box_size: f32,
    pub excite: f32,
    pub pitch_idx: usize,
}

#[derive(Clone, Debug)]
pub struct TendrilChain {
    pub is_antenna: bool,
    pub attach_node: usize,
    pub side_offset: Vec2,
    pub base_angle_offset: f32,
    pub spacing: f32,
    pub nodes: Vec<TendrilNode>,
}

#[derive(Clone, Copy, Debug)]
pub struct TrailSample {
    pub pos: Vec2,
    pub angle: f32,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct BodyRig {
    pub nodes: Vec<BodyNode>,
    pub links: Vec<ElasticLink>,
    pub limbs: Vec<ArticulatedLimb>,
    pub tendrils: Vec<TendrilChain>,
    pub trail: VecDeque<TrailSample>,
    pub trail_timer: f32,
    birth_scale: f32,
    development_enabled: bool,
    coherent_chain: bool,
    gait: crate::gait::Gait,
    gait_phase: f32,
    motor_gain: f32,
}

impl BodyRig {
    pub fn from_genome(genome: &Genome, spawn_pos: Vec2, growth_scale: f32) -> Self {
        let mut rng = SplitMix64::new(genome.seed ^ 0xB0D1_A4A7_0000_0001);
        let scale = (genome.anatomy.base_scale * growth_scale.clamp(0.85, 1.45)).clamp(0.6, 2.0);

        let mut nodes = Vec::new();
        let mut links = Vec::new();
        let mut limbs = Vec::new();
        let mut tendrils = Vec::new();

        match genome.topology {
            BodyTopology::ArthropodChain | BodyTopology::SerpentineRibbon => {
                build_chain_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
            BodyTopology::RadialMedusa => {
                build_radial_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
            BodyTopology::BranchingDendrite => {
                build_dendrite_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
            BodyTopology::AsymmetricAutomaton => {
                build_asymmetric_topology(
                    genome, spawn_pos, scale, &mut nodes, &mut links, &mut rng,
                );
            }
            BodyTopology::FractalLattice => {
                build_fractal_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
            BodyTopology::PolyCoreColony => {
                build_colony_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
            BodyTopology::TensegrityWeb => {
                build_tensegrity_topology(genome, spawn_pos, scale, &mut nodes, &mut links);
            }
        }

        fit_morph_node_count(genome, scale, &mut nodes, &mut links);

        // Apply portable segment dimensions to the existing topology and physics rig.
        for (i, node) in nodes.iter_mut().enumerate() {
            if let Some(segment) = genome.morph.segments.get(i) {
                node.width = segment.width_px() * scale;
                node.length = segment.length_px() * scale;
                node.local_angle += segment.local_angle();
                node.angle += segment.local_angle();
            }
        }
        let microfauna = crate::microfauna::Form::identify(genome);
        let coherent_chain = microfauna.is_some();
        if coherent_chain {
            let grained = Vec2::new(1.0, 0.0);
            for i in 1..nodes.len() {
                let spacing = (nodes[i - 1].length + nodes[i].length) * 0.53;
                nodes[i].pos = nodes[i - 1].pos + grained * spacing;
            }
            for link in &mut links {
                link.rest_len = nodes[link.a].pos.distance(nodes[link.b].pos);
            }
        }
        build_limbs(genome, scale, &nodes, &mut limbs, &mut rng);
        build_tendrils(genome, scale, &nodes, &mut tendrils);

        if !genome.morph.segments.is_empty() {
            apply_morph_appendages(genome, scale, &nodes, &mut limbs, &mut tendrils);
        }

        Self {
            nodes,
            links,
            limbs,
            tendrils,
            trail: VecDeque::with_capacity(MAX_TRAIL_SAMPLES),
            trail_timer: 0.0,
            birth_scale: scale,
            development_enabled: false,
            coherent_chain,
            gait: crate::gait::Gait::from_genome(genome, microfauna),
            gait_phase: 0.0,
            motor_gain: 1.0,
        }
    }

    /// Enable dynamic stages in the desktop Sanctuary; base rig callers retain
    /// the original full-trait proportions.
    pub fn enable_development(&mut self, genome: &Genome) {
        if self.development_enabled {
            return;
        }
        self.development_enabled = true;
        for link in &mut self.links {
            let (Some(a), Some(b)) = (
                genome.morph.segments.get(link.a),
                genome.morph.segments.get(link.b),
            ) else {
                continue;
            };
            link.stiffness = (link.stiffness * Suture::between(a, b).stiffness()).clamp(0.0, 1.0);
        }
    }

    #[inline]
    pub fn head_pos(&self) -> Vec2 {
        self.nodes.first().map(|n| n.pos).unwrap_or(Vec2::ZERO)
    }

    #[inline]
    pub fn centroid(&self) -> Vec2 {
        if self.nodes.is_empty() {
            return Vec2::ZERO;
        }
        let sum = self.nodes.iter().fold(Vec2::ZERO, |acc, n| acc + n.pos);
        sum / (self.nodes.len() as f32)
    }

    /// Updates node kinematics, IK limbs, and Verlet tendrils. Returns newly landed footstep limb indices.
    pub fn update_kinematics(
        &mut self,
        genome: &Genome,
        dt: f32,
        phase: f32,
        vel: Vec2,
        growth_scale: f32,
    ) -> Vec<usize> {
        let mut landed = Vec::new();
        self.update_kinematics_into(genome, dt, phase, vel, growth_scale, &mut landed);
        landed
    }

    pub fn gait_gain(&self) -> f32 {
        self.motor_gain
    }

    pub fn set_motor_gain(&mut self, gain: f32) {
        self.motor_gain = if gain.is_finite() {
            gain.clamp(0.88, 1.12)
        } else {
            1.
        };
    }

    pub fn update_kinematics_into(
        &mut self,
        genome: &Genome,
        dt: f32,
        phase: f32,
        vel: Vec2,
        growth_scale: f32,
        landed: &mut Vec<usize>,
    ) {
        landed.clear();
        let dt_c = dt.min(0.033);
        let scale = (genome.anatomy.base_scale * growth_scale.clamp(0.85, 1.45)).clamp(0.6, 2.0);
        if self.nodes.is_empty() {
            return;
        }

        for (node, gene) in self.nodes.iter_mut().zip(&genome.morph.segments) {
            let reveal = if self.development_enabled {
                expression(growth_scale, node.branch_level, gene.flex)
            } else {
                1.0
            };
            node.width = gene.width_px() * scale * reveal;
            node.length = gene.length_px() * scale * reveal;
        }

        // Advance core node 0
        self.nodes[0].pos += vel * dt_c;
        if vel.length_squared() > 4.0 {
            let target_ang = vel.y.atan2(vel.x);
            self.nodes[0].angle =
                lerp_angle(self.nodes[0].angle, target_ang, (dt_c * 9.0).min(1.0));
        }
        self.nodes[0].excite = (self.nodes[0].excite - dt_c * 2.4).max(0.0);

        match genome.topology {
            BodyTopology::ArthropodChain | BodyTopology::SerpentineRibbon => {
                update_chain_nodes(genome, &mut self.nodes, dt_c, phase, self.coherent_chain);
            }
            BodyTopology::RadialMedusa => {
                update_radial_nodes(genome, &mut self.nodes, dt_c, phase, scale);
            }
            BodyTopology::BranchingDendrite => {
                update_dendrite_nodes(genome, &mut self.nodes, dt_c, phase, scale);
            }
            BodyTopology::AsymmetricAutomaton => {
                update_asymmetric_nodes(genome, &mut self.nodes, dt_c, phase, scale);
            }
            BodyTopology::FractalLattice => {
                update_fractal_nodes(genome, &mut self.nodes, dt_c, phase, scale);
            }
            BodyTopology::PolyCoreColony => {
                update_colony_nodes(genome, &mut self.nodes, &self.links, dt_c, phase, vel);
            }
            BodyTopology::TensegrityWeb => {
                update_tensegrity_nodes(genome, &mut self.nodes, &self.links, dt_c, phase, vel);
            }
        }

        // Update IK limbs and collect landed footsteps
        let mut active_steps = self.limbs.iter().filter(|l| l.is_stepping).count();
        let max_concurrent_steps = (self.limbs.len() / 2).clamp(2, 6);
        let speed = vel.length();
        if speed > 3.0 {
            self.gait_phase = (self.gait_phase
                + dt_c * self.motor_gain * crate::motor_pulse::stride_hz(speed))
            .rem_euclid(1.0);
        }
        let mut leg_ordinals = [0_usize; 2];

        for l_idx in 0..self.limbs.len() {
            let node_idx = self.limbs[l_idx].node_idx.min(self.nodes.len() - 1);
            let seg = &self.nodes[node_idx];
            let seg_pos = seg.pos;
            let seg_ang = seg.angle + self.limbs[l_idx].base_angle;
            let forward = Vec2::from_angle(seg_ang);
            let right = forward.perp();

            let limb = &mut self.limbs[l_idx];
            let reveal = if let Some(gene) = genome
                .morph
                .segments
                .get(node_idx)
                .filter(|_| self.development_enabled)
            {
                expression(growth_scale, seg.branch_level, gene.flex) * scale / self.birth_scale
            } else {
                1.0
            };
            let reach = limb.rest_reach * reveal;
            let socket = genome
                .morph
                .segments
                .get(node_idx)
                .filter(|_| self.development_enabled)
                .map_or(0.0, |gene| socket_shift(gene, seg.length));
            limb.hip_pos = seg_pos + right * (limb.side * seg.width * 0.48) + forward * socket;
            limb.touch_offset *= (1.0 - dt_c * 8.0).max(0.0);
            limb.excite_knee = (limb.excite_knee - dt_c * 2.5).max(0.0);
            limb.excite_ankle = (limb.excite_ankle - dt_c * 2.5).max(0.0);
            limb.excite_foot = (limb.excite_foot - dt_c * 2.5).max(0.0);

            if self.gait != crate::gait::Gait::Retained {
                let side = usize::from(limb.side > 0.0);
                let rank = leg_ordinals[side];
                leg_ordinals[side] += 1;
                let reach = reach.max(1.0);
                // Stagger hip sockets along the torso even when more than one
                // pair shares the exact same inherited segment.
                let fan = (limb.rest_forward / limb.rest_reach.max(1.0)).clamp(-0.9, 0.9);
                limb.hip_pos += forward * (seg.length * fan * 0.23);
                if self.gait == crate::gait::Gait::Airborne {
                    let tremor = (phase * 1.9 + rank as f32 * 0.34).sin() * 0.045;
                    let tucked = limb.hip_pos + right * (limb.side * reach * (0.43 + tremor))
                        - forward * (reach * (0.73 + rank as f32 * 0.04));
                    limb.foot_pos = limb.foot_pos.lerp(tucked, 1.0 - (-dt_c * 17.0).exp());
                    limb.is_stepping = false;
                    limb.step_prog = 1.0;
                } else {
                    let offset = if self.gait == crate::gait::Gait::Traveling {
                        rank as f32 * 0.145 + side as f32 * 0.42
                    } else {
                        ((rank + side) % 2) as f32 * 0.5
                    };
                    let cadence = (self.gait_phase + offset).rem_euclid(1.0);
                    let neutral = limb.hip_pos
                        + right * (limb.side * reach * 0.96)
                        + forward * (limb.rest_forward * reveal);
                    let travel = vel.normalize_or_zero() * (speed * 0.105).min(reach * 0.44);
                    let ideal = neutral + travel;
                    if limb.is_stepping {
                        limb.step_prog += dt_c * (6.2 + speed / 23.0).clamp(6.2, 13.0);
                        let t = limb.step_prog.min(1.0);
                        let eased = t * t * (3.0 - 2.0 * t);
                        limb.foot_pos = limb.step_start.lerp(limb.step_target, eased)
                            + right * (limb.side * reach * 0.21 * (t * std::f32::consts::PI).sin());
                        if t >= 1.0 {
                            limb.foot_pos = limb.step_target;
                            limb.is_stepping = false;
                            limb.excite_foot = 0.75;
                            active_steps = active_steps.saturating_sub(1);
                            landed.push(l_idx);
                        }
                    } else {
                        let error = limb.foot_pos.distance(ideal);
                        let timely = speed > 4.0 && cadence < 0.32 && error > reach * 0.23;
                        let recovery = limb.hip_pos.distance(limb.foot_pos) > reach * 1.40
                            || (speed < 4.0 && error > reach * 0.55);
                        if (timely || recovery) && active_steps < max_concurrent_steps {
                            limb.is_stepping = true;
                            limb.step_prog = 0.0;
                            limb.step_start = limb.foot_pos;
                            limb.step_target = ideal;
                            active_steps += 1;
                        }
                    }
                }
                solve_arthropod(limb, reach, right);
                continue;
            }

            let gait_wave = match genome.locomotion {
                LocomotionStyle::PeristalticTumble => {
                    (phase * 1.4 + l_idx as f32 * 0.7).sin() * 8.0
                }
                LocomotionStyle::DendriticReach => (phase * 0.9 + l_idx as f32).cos() * 10.0,
                _ => 0.0,
            };

            let ideal_foot = limb.hip_pos
                + right * (limb.side * reach)
                + forward * (limb.rest_forward * reveal + gait_wave)
                + vel * 0.14;

            if !limb.is_stepping {
                let err = limb.foot_pos.distance(ideal_foot);
                if err > reach * 0.48 && active_steps < max_concurrent_steps {
                    limb.is_stepping = true;
                    limb.step_prog = 0.0;
                    limb.step_start = limb.foot_pos;
                    limb.step_target = ideal_foot + vel * 0.11;
                    active_steps += 1;
                }
            } else {
                limb.step_prog += dt_c * 7.2 * genome.speed_mul;
                if limb.step_prog >= 1.0 {
                    limb.step_prog = 1.0;
                    limb.foot_pos = limb.step_target;
                    limb.is_stepping = false;
                    limb.excite_foot = 0.75;
                    landed.push(l_idx);
                } else {
                    let t = limb.step_prog;
                    let smooth = t * t * (3.0 - 2.0 * t);
                    let lift = (t * std::f32::consts::PI).sin() * 15.0;
                    limb.foot_pos =
                        limb.step_start.lerp(limb.step_target, smooth) + right * (limb.side * lift);
                }
            }

            if limb.three_segment {
                solve_arthropod(limb, reach.max(1.0), right);
                continue;
            }
            let span = (limb.foot_pos + limb.touch_offset) - limb.hip_pos;
            let span_len = span.length().max(1.0);
            let span_dir = span / span_len;
            let bend_perp = span_dir.perp() * limb.side;
            let arch = (reach * 1.15 - span_len).max(12.0) * 0.42;

            limb.knee_pos = limb.hip_pos + span * 0.36 + bend_perp * arch + limb.touch_offset * 0.6;
            limb.ankle_pos = if limb.three_segment {
                limb.hip_pos + span * 0.72 + bend_perp * (arch * 0.48) + limb.touch_offset * 0.3
            } else {
                limb.knee_pos.lerp(limb.foot_pos + limb.touch_offset, 0.52)
            };
        }

        // Update Verlet tendrils
        let mut chain_genes = genome
            .morph
            .appendages
            .iter()
            .filter(|gene| gene.class() == AppendageClass::Chain)
            .flat_map(|gene| std::iter::repeat_n(gene, gene.physical_count()));
        for (t_idx, tent) in self.tendrils.iter_mut().enumerate() {
            let expressed = chain_genes
                .next()
                .filter(|_| self.development_enabled)
                .map(Expression::from_gene);
            let node_idx = tent.attach_node.min(self.nodes.len() - 1);
            let attach = &self.nodes[node_idx];
            let spacing = if let Some(gene) = genome
                .morph
                .segments
                .get(node_idx)
                .filter(|_| self.development_enabled)
            {
                tent.spacing * expression(growth_scale, attach.branch_level, gene.flex) * scale
                    / self.birth_scale
            } else {
                tent.spacing
            };
            let forward = Vec2::from_angle(attach.angle);
            let right = forward.perp();
            let socket = genome
                .morph
                .segments
                .get(node_idx)
                .filter(|_| self.development_enabled)
                .map_or(0.0, |gene| socket_shift(gene, attach.length));
            let root_pos =
                attach.pos + forward * (tent.side_offset.x + socket) + right * tent.side_offset.y;
            let world_base_ang = attach.angle + tent.base_angle_offset;
            let base_dir = Vec2::from_angle(world_base_ang);
            let wave_perp = base_dir.perp();

            if let Some(first) = tent.nodes.first_mut() {
                first.pos = root_pos;
                first.excite = (first.excite - dt_c * 2.4).max(0.0);
            }

            for n_i in 1..tent.nodes.len() {
                let prev = tent.nodes[n_i - 1].pos;
                let frac = n_i as f32 / (tent.nodes.len() as f32);
                let wave = ((phase * genome.anatomy.oscillation_freq * 0.7 - n_i as f32 * 0.5
                    + t_idx as f32)
                    .sin())
                    * 28.0
                    * frac;
                let (aim, stiffness) = if let Some(expression) = expressed {
                    let (bend, stiffness) = expression.chain_pose(phase, frac);
                    let sign = if tent.side_offset.y < 0.0 { -1.0 } else { 1.0 };
                    (base_dir.rotate(bend * sign), stiffness)
                } else {
                    (base_dir, 0.62)
                };
                let desired = prev + aim * (spacing * 1.05) + wave_perp * (wave * dt_c);
                let cur = &mut tent.nodes[n_i];
                cur.pos += cur.vel * dt_c;
                cur.vel *= (1.0 - dt_c * 6.0).max(0.0);
                let offset = cur.pos - prev;
                let clamped = if offset.length() > 85.0 {
                    aim * spacing
                } else {
                    offset.normalize_or_zero() * spacing
                };
                cur.pos = prev
                    + clamped
                    + (desired - cur.pos) * (dt_c * (5.0 / 0.62) * stiffness).min(1.0);
                cur.excite = (cur.excite - dt_c * 2.4).max(0.0);
            }
        }

        // Record afterimage trail
        self.trail_timer += dt_c;
        if self.trail_timer >= 0.045 {
            self.trail_timer = 0.0;
            if self.trail.len() >= MAX_TRAIL_SAMPLES {
                self.trail.pop_front();
            }
            self.trail.push_back(TrailSample {
                pos: self.nodes[0].pos,
                angle: self.nodes[0].angle,
                radius: self.nodes[0].width * 0.5,
            });
        }
    }
}

/// Morphology owns physical node count without rewriting the portable v2 anatomy fields.
fn morph_node_count(genome: &Genome) -> Option<usize> {
    (!genome.morph.segments.is_empty()).then_some(genome.morph.segments.len())
}

/// Existing builders preserve each topology's structure. Trim surplus branches or grow
/// new tiered branches so every inherited segment has exactly one physical body node.
fn fit_morph_node_count(
    genome: &Genome,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    let Some(count) = morph_node_count(genome) else {
        return;
    };
    nodes.truncate(count);
    links.retain(|link| link.a < count && link.b < count);
    while nodes.len() < count {
        let i = nodes.len();
        let parent = match genome.topology {
            BodyTopology::BranchingDendrite | BodyTopology::FractalLattice => (i - 1) / 2,
            _ => i - 1,
        };
        let mut node = nodes[parent].clone();
        let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
        let angle = node.local_angle + side * 0.7;
        let reach = (genome.morph.segments[parent].length_px()
            + genome.morph.segments[i].length_px())
            * scale
            * 0.5;
        node.parent_idx = Some(parent);
        node.branch_level = node.branch_level.saturating_add(1);
        node.local_offset = Vec2::from_angle(angle) * reach;
        node.local_angle = angle;
        node.pos += node.local_offset;
        node.angle = angle;
        node.pitch_idx = i % 16;
        nodes.push(node);
        links.push(ElasticLink {
            a: parent,
            b: i,
            rest_len: reach,
            stiffness: 0.85,
            kind: LinkKind::Strut,
        });
    }
}

/// Flexibility modulates each inherited oscillator; absent morphology retains legacy motion.
fn segment_motion(genome: &Genome, index: usize, phase: f32) -> (f32, f32) {
    genome.morph.segments.get(index).map_or((1.0, 0.0), |gene| {
        let flex = 0.1 + gene.flex as f32 / 255.0 * 0.9;
        let shift = gene.osc_phase as f32 / 255.0 * std::f32::consts::TAU;
        let wave = (phase * genome.anatomy.oscillation_freq + shift).sin() * gene.osc_amp as f32
            / 255.0
            * 0.4
            * flex;
        (flex, wave)
    })
}

fn segment_rest_angle(genome: &Genome, index: usize) -> f32 {
    genome
        .morph
        .segments
        .get(index)
        .map_or(0.0, |gene| gene.local_angle())
}

fn taper_factor(profile: u8, frac: f32, idx: usize) -> f32 {
    match profile % 6 {
        0 => 1.0 - frac * 0.52,
        1 => (frac * std::f32::consts::PI).sin() * 0.55 + 0.55,
        2 => {
            if idx.is_multiple_of(2) {
                1.14
            } else {
                0.72
            }
        }
        3 => 1.0 - ((frac - 0.5).abs() * 1.1) + 0.35,
        4 => {
            if idx == 0 {
                1.32
            } else {
                0.86 - frac * 0.32
            }
        }
        _ => 0.96,
    }
}

fn build_chain_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    let count = morph_node_count(genome).unwrap_or(genome.anatomy.segment_count as usize);
    let is_serpentine = genome.topology == BodyTopology::SerpentineRibbon;
    let base_w = if is_serpentine {
        24.0 * scale
    } else if count <= 3 {
        52.0 * scale
    } else {
        32.0 * scale
    };
    let base_l = if is_serpentine {
        22.0 * scale
    } else if count <= 3 {
        48.0 * scale
    } else {
        26.0 * scale
    };

    let mut accum_x = 0.0_f32;
    for i in 0..count {
        let frac = i as f32 / count.max(1) as f32;
        let tf = taper_factor(genome.anatomy.taper_profile, frac, i);
        let w = (base_w * tf).max(11.0);
        let l = (base_l * tf.max(0.72)).max(13.0);
        let pos = spawn_pos + Vec2::new(accum_x, 0.0);
        accum_x += l * if is_serpentine { 0.82 } else { 0.88 };
        nodes.push(BodyNode {
            pos,
            vel: Vec2::ZERO,
            angle: std::f32::consts::PI,
            width: w,
            length: l,
            style: if i % 2 == 0 {
                genome.primary_chamber
            } else {
                genome.secondary_chamber
            },
            excite: 0.0,
            pitch_idx: i % 16,
            parent_idx: if i == 0 { None } else { Some(i - 1) },
            branch_level: 0,
            local_offset: Vec2::new(l * 0.85, 0.0),
            local_angle: 0.0,
        });
        if i > 0 {
            links.push(ElasticLink {
                a: i - 1,
                b: i,
                rest_len: l * 0.86,
                stiffness: 0.9,
                kind: LinkKind::Strut,
            });
        }
    }
}

fn build_radial_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    let folds = morph_node_count(genome)
        .map(|count| count - 1)
        .unwrap_or_else(|| match genome.symmetry {
            SymmetryMode::Radial { folds } => folds.clamp(4, 9) as usize,
            _ => (genome.anatomy.segment_count as usize).clamp(5, 8),
        });
    let core_r = 46.0 * scale;
    nodes.push(BodyNode {
        pos: spawn_pos,
        vel: Vec2::ZERO,
        angle: 0.0,
        width: core_r,
        length: core_r,
        style: genome.primary_chamber,
        excite: 0.0,
        pitch_idx: 0,
        parent_idx: None,
        branch_level: 0,
        local_offset: Vec2::ZERO,
        local_angle: 0.0,
    });

    let ring_r = 44.0 * scale;
    for i in 0..folds {
        let ang = (i as f32 / folds as f32) * std::f32::consts::TAU;
        let offset = Vec2::from_angle(ang) * ring_r;
        nodes.push(BodyNode {
            pos: spawn_pos + offset,
            vel: Vec2::ZERO,
            angle: ang,
            width: 22.0 * scale,
            length: 26.0 * scale,
            style: genome.secondary_chamber,
            excite: 0.0,
            pitch_idx: (i + 1) % 16,
            parent_idx: Some(0),
            branch_level: 1,
            local_offset: offset,
            local_angle: ang,
        });
        links.push(ElasticLink {
            a: 0,
            b: i + 1,
            rest_len: ring_r,
            stiffness: 0.85,
            kind: LinkKind::Filament,
        });
        let next = ((i + 1) % folds) + 1;
        links.push(ElasticLink {
            a: i + 1,
            b: next,
            rest_len: ring_r * (std::f32::consts::PI / folds as f32).sin() * 2.0,
            stiffness: 0.6,
            kind: LinkKind::Tendon,
        });
    }
}

fn build_dendrite_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    nodes.push(BodyNode {
        pos: spawn_pos,
        vel: Vec2::ZERO,
        angle: std::f32::consts::PI,
        width: 34.0 * scale,
        length: 34.0 * scale,
        style: genome.primary_chamber,
        excite: 0.0,
        pitch_idx: 0,
        parent_idx: None,
        branch_level: 0,
        local_offset: Vec2::ZERO,
        local_angle: 0.0,
    });

    let trunk_count = (genome.anatomy.segment_count as usize / 2).clamp(2, 4);
    let mut prev = 0_usize;
    for t in 1..=trunk_count {
        let off = Vec2::new(-28.0 * scale, 0.0);
        let idx = nodes.len();
        nodes.push(BodyNode {
            pos: nodes[prev].pos + off,
            vel: Vec2::ZERO,
            angle: std::f32::consts::PI,
            width: (30.0 - t as f32 * 3.5).max(14.0) * scale,
            length: 26.0 * scale,
            style: genome.secondary_chamber,
            excite: 0.0,
            pitch_idx: idx % 16,
            parent_idx: Some(prev),
            branch_level: 0,
            local_offset: off,
            local_angle: std::f32::consts::PI,
        });
        links.push(ElasticLink {
            a: prev,
            b: idx,
            rest_len: 28.0 * scale,
            stiffness: 0.9,
            kind: LinkKind::Strut,
        });
        prev = idx;
    }

    let max_depth = genome.anatomy.branch_depth.clamp(1, 3);
    let mut frontier: Vec<(usize, u8, f32)> = (0..=trunk_count).map(|i| (i, 0, 0.0)).collect();
    for depth in 1..=max_depth {
        let mut next_frontier = Vec::new();
        for (parent, _, parent_ang) in frontier {
            if nodes.len() >= 18 {
                break;
            }
            for side in [-1.0_f32, 1.0_f32] {
                if nodes.len() >= 18 {
                    break;
                }
                let branch_ang = parent_ang
                    + side * (0.68 / depth as f32)
                    + genome.anatomy.asymmetry_bias * 0.18;
                let reach = (34.0 / (depth as f32 * 0.75 + 0.5)) * scale;
                let off = Vec2::from_angle(branch_ang) * reach;
                let idx = nodes.len();
                nodes.push(BodyNode {
                    pos: nodes[parent].pos + off,
                    vel: Vec2::ZERO,
                    angle: branch_ang,
                    width: (22.0 / depth as f32).max(10.0) * scale,
                    length: (22.0 / depth as f32).max(11.0) * scale,
                    style: if depth % 2 == 1 {
                        genome.secondary_chamber
                    } else {
                        genome.primary_chamber
                    },
                    excite: 0.0,
                    pitch_idx: idx % 16,
                    parent_idx: Some(parent),
                    branch_level: depth,
                    local_offset: off,
                    local_angle: branch_ang,
                });
                links.push(ElasticLink {
                    a: parent,
                    b: idx,
                    rest_len: reach,
                    stiffness: 0.85,
                    kind: LinkKind::Strut,
                });
                next_frontier.push((idx, depth, branch_ang));
            }
        }
        frontier = next_frontier;
    }
}

fn build_asymmetric_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
    rng: &mut SplitMix64,
) {
    let count = morph_node_count(genome)
        .unwrap_or_else(|| (genome.anatomy.segment_count as usize).clamp(4, 9));
    nodes.push(BodyNode {
        pos: spawn_pos,
        vel: Vec2::ZERO,
        angle: 0.0,
        width: 40.0 * scale,
        length: 44.0 * scale,
        style: genome.primary_chamber,
        excite: 0.0,
        pitch_idx: 0,
        parent_idx: None,
        branch_level: 0,
        local_offset: Vec2::ZERO,
        local_angle: 0.0,
    });

    for i in 1..count {
        let parent = (rng.range_u32(0, i as u32)) as usize;
        let ang = rng.range_f32(-std::f32::consts::PI, std::f32::consts::PI)
            + genome.anatomy.asymmetry_bias * 0.5;
        let dist = rng.range_f32(28.0, 56.0) * scale;
        let offset = Vec2::from_angle(ang) * dist;
        nodes.push(BodyNode {
            pos: nodes[parent].pos + offset,
            vel: Vec2::ZERO,
            angle: ang,
            width: rng.range_f32(14.0, 32.0) * scale,
            length: rng.range_f32(16.0, 34.0) * scale,
            style: if i % 2 == 0 {
                genome.primary_chamber
            } else {
                genome.secondary_chamber
            },
            excite: 0.0,
            pitch_idx: i % 16,
            parent_idx: Some(parent),
            branch_level: 1,
            local_offset: offset,
            local_angle: ang,
        });
        links.push(ElasticLink {
            a: parent,
            b: i,
            rest_len: dist,
            stiffness: 0.78,
            kind: if i % 2 == 0 {
                LinkKind::Strut
            } else {
                LinkKind::Tendon
            },
        });
    }
}

fn build_fractal_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    nodes.push(BodyNode {
        pos: spawn_pos,
        vel: Vec2::ZERO,
        angle: 0.0,
        width: 42.0 * scale,
        length: 42.0 * scale,
        style: genome.primary_chamber,
        excite: 0.0,
        pitch_idx: 0,
        parent_idx: None,
        branch_level: 0,
        local_offset: Vec2::ZERO,
        local_angle: 0.0,
    });

    let branches = match genome.symmetry {
        SymmetryMode::Radial { folds } => folds.clamp(3, 6) as usize,
        _ => 4,
    };
    let ring1_r = 46.0 * scale;
    for b in 0..branches {
        let ang = (b as f32 / branches as f32) * std::f32::consts::TAU;
        let off = Vec2::from_angle(ang) * ring1_r;
        let idx = nodes.len();
        nodes.push(BodyNode {
            pos: spawn_pos + off,
            vel: Vec2::ZERO,
            angle: ang,
            width: 24.0 * scale,
            length: 24.0 * scale,
            style: genome.secondary_chamber,
            excite: 0.0,
            pitch_idx: idx % 16,
            parent_idx: Some(0),
            branch_level: 1,
            local_offset: off,
            local_angle: ang,
        });
        links.push(ElasticLink {
            a: 0,
            b: idx,
            rest_len: ring1_r,
            stiffness: 0.9,
            kind: LinkKind::Strut,
        });

        // Second fractal tier around each primary vertex
        let sub_r = 22.0 * scale;
        for sub in [-1.0_f32, 1.0_f32] {
            if nodes.len() >= 18 {
                break;
            }
            let sub_ang = ang + sub * 0.85;
            let sub_off = Vec2::from_angle(sub_ang) * sub_r;
            let sub_idx = nodes.len();
            nodes.push(BodyNode {
                pos: nodes[idx].pos + sub_off,
                vel: Vec2::ZERO,
                angle: sub_ang,
                width: 13.0 * scale,
                length: 13.0 * scale,
                style: genome.primary_chamber,
                excite: 0.0,
                pitch_idx: sub_idx % 16,
                parent_idx: Some(idx),
                branch_level: 2,
                local_offset: sub_off,
                local_angle: sub_ang,
            });
            links.push(ElasticLink {
                a: idx,
                b: sub_idx,
                rest_len: sub_r,
                stiffness: 0.85,
                kind: LinkKind::Filament,
            });
        }
    }
}

fn build_colony_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    let requested = morph_node_count(genome);
    let cores = (genome.anatomy.colony_cores.clamp(2, 4) as usize).min(requested.unwrap_or(18));
    let total =
        requested.unwrap_or_else(|| (genome.anatomy.segment_count as usize).clamp(cores + 2, 12));

    for c in 0..cores {
        let ang = (c as f32 / cores as f32) * std::f32::consts::TAU;
        let r = if c == 0 { 0.0 } else { 44.0 * scale };
        let pos = spawn_pos + Vec2::from_angle(ang) * r;
        nodes.push(BodyNode {
            pos,
            vel: Vec2::ZERO,
            angle: ang,
            width: 30.0 * scale,
            length: 30.0 * scale,
            style: genome.primary_chamber,
            excite: 0.0,
            pitch_idx: c % 16,
            parent_idx: if c == 0 { None } else { Some(0) },
            branch_level: 0,
            local_offset: Vec2::from_angle(ang) * r,
            local_angle: ang,
        });
        if c > 0 {
            links.push(ElasticLink {
                a: 0,
                b: c,
                rest_len: 46.0 * scale,
                stiffness: 0.55,
                kind: LinkKind::Filament,
            });
        }
    }

    for i in cores..total {
        let core_idx = i % cores;
        let ang = (i as f32 * 2.399_963) % std::f32::consts::TAU;
        let off = Vec2::from_angle(ang) * (28.0 * scale);
        nodes.push(BodyNode {
            pos: nodes[core_idx].pos + off,
            vel: Vec2::ZERO,
            angle: ang,
            width: 16.0 * scale,
            length: 16.0 * scale,
            style: genome.secondary_chamber,
            excite: 0.0,
            pitch_idx: i % 16,
            parent_idx: Some(core_idx),
            branch_level: 1,
            local_offset: off,
            local_angle: ang,
        });
        links.push(ElasticLink {
            a: core_idx,
            b: i,
            rest_len: 30.0 * scale,
            stiffness: 0.65,
            kind: LinkKind::Tendon,
        });
    }
}

fn build_tensegrity_topology(
    genome: &Genome,
    spawn_pos: Vec2,
    scale: f32,
    nodes: &mut Vec<BodyNode>,
    links: &mut Vec<ElasticLink>,
) {
    let vertices = morph_node_count(genome)
        .map(|count| count - 1)
        .unwrap_or_else(|| (genome.anatomy.segment_count as usize).clamp(5, 8));
    let r = 46.0 * scale;
    nodes.push(BodyNode {
        pos: spawn_pos,
        vel: Vec2::ZERO,
        angle: 0.0,
        width: 24.0 * scale,
        length: 24.0 * scale,
        style: genome.primary_chamber,
        excite: 0.0,
        pitch_idx: 0,
        parent_idx: None,
        branch_level: 0,
        local_offset: Vec2::ZERO,
        local_angle: 0.0,
    });

    for i in 0..vertices {
        let ang = (i as f32 / vertices as f32) * std::f32::consts::TAU;
        let off = Vec2::from_angle(ang) * r;
        let idx = i + 1;
        nodes.push(BodyNode {
            pos: spawn_pos + off,
            vel: Vec2::ZERO,
            angle: ang,
            width: 17.0 * scale,
            length: 17.0 * scale,
            style: genome.secondary_chamber,
            excite: 0.0,
            pitch_idx: idx % 16,
            parent_idx: Some(0),
            branch_level: 1,
            local_offset: off,
            local_angle: ang,
        });
        links.push(ElasticLink {
            a: 0,
            b: idx,
            rest_len: r,
            stiffness: 0.85,
            kind: LinkKind::Strut,
        });
    }

    for i in 0..vertices {
        let a = i + 1;
        let b = ((i + 1) % vertices) + 1;
        let opp = ((i + vertices / 2) % vertices) + 1;
        links.push(ElasticLink {
            a,
            b,
            rest_len: nodes[a].pos.distance(nodes[b].pos),
            stiffness: 0.72,
            kind: LinkKind::Tendon,
        });
        if i < vertices / 2 {
            links.push(ElasticLink {
                a,
                b: opp,
                rest_len: r * 1.95,
                stiffness: 0.9,
                kind: LinkKind::Strut,
            });
        }
    }
}

/// Expand mirrored appendage genes onto the existing IK and Verlet solvers.
fn apply_morph_appendages(
    genome: &Genome,
    scale: f32,
    nodes: &[BodyNode],
    limbs: &mut Vec<ArticulatedLimb>,
    tendrils: &mut Vec<TendrilChain>,
) {
    use crate::morph::AppendageClass;
    if nodes.is_empty() {
        return;
    }
    let mut templates = genome.clone();
    templates.anatomy.limb_pairs = 1;
    templates.anatomy.tendril_count = 1;
    templates.symmetry = SymmetryMode::Bilateral;
    let mut fallback_limbs = Vec::new();
    build_limbs(
        &templates,
        scale,
        nodes,
        &mut fallback_limbs,
        &mut SplitMix64::new(genome.seed),
    );
    let mut fallback_chains = Vec::new();
    build_tendrils(&templates, scale, nodes, &mut fallback_chains);
    let microfauna = crate::microfauna::Form::identify(genome);
    limbs.clear();
    tendrils.clear();
    for gene in &genome.morph.appendages {
        let node_idx = gene.segment as usize;
        let Some(node) = nodes.get(node_idx) else {
            continue;
        };
        let sides: &[f32] = match gene.side {
            0 => &[-1.],
            1 => &[1.],
            2 => &[-1., 1.],
            _ => &[0.],
        };
        for &side in sides {
            let axis = Vec2::from_angle(node.angle);
            let direction = if side == 0. {
                -axis
            } else {
                axis.perp() * side
            };
            let hip = node.pos + direction * node.width * 0.45;
            let reach = gene.length_px() * scale;
            match gene.class() {
                AppendageClass::Limb => {
                    let mut limb = fallback_limbs[0].clone();
                    limb.node_idx = node_idx;
                    limb.side = if side == 0. { 1. } else { side };
                    limb.rest_reach = reach;
                    if microfauna.is_some() {
                        let fan = (f32::from(gene.curl) - 128.0) / 128.0;
                        limb.rest_forward = reach * fan * 0.86;
                    }
                    limb.joint_shape = gene.node_shape;
                    limb.three_segment = gene.joints >= 3;
                    limb.hip_pos = hip;
                    limb.foot_pos = hip + direction * reach;
                    limb.knee_pos = hip.lerp(limb.foot_pos, 0.36);
                    limb.ankle_pos = hip.lerp(limb.foot_pos, 0.72);
                    limb.step_start = limb.foot_pos;
                    limb.step_target = limb.foot_pos;
                    limb.pitch_idx = limbs.len() % 16;
                    limbs.push(limb);
                }
                AppendageClass::Chain => {
                    let mut chain = fallback_chains[0].clone();
                    chain.attach_node = node_idx;
                    // The moth scaffold uses branched head antennae (kind 6).
                    chain.is_antenna = gene.kind == 1 || (node_idx == 0 && gene.kind == 6);
                    chain.side_offset = Vec2::new(0., side * node.width * 0.25);
                    chain.base_angle_offset = direction.y.atan2(direction.x) - node.angle;
                    if microfauna.is_some() && gene.kind == 1 {
                        chain.base_angle_offset -= side * 0.83;
                    }
                    let count = gene.joints as usize + 2;
                    chain.spacing = reach / count as f32;
                    let template = chain.nodes[0].clone();
                    chain.nodes = (0..count)
                        .map(|i| {
                            let mut n = template.clone();
                            n.pos = hip + direction * (i as f32 * chain.spacing);
                            n.box_size = (6. * scale) * (1. - i as f32 / count as f32 * 0.7);
                            n.pitch_idx = i % 16;
                            n
                        })
                        .collect();
                    tendrils.push(chain);
                }
                AppendageClass::Flap => {} // Animated membrane plates are drawn directly from genes.
            }
        }
    }
}

fn build_limbs(
    genome: &Genome,
    scale: f32,
    nodes: &[BodyNode],
    limbs: &mut Vec<ArticulatedLimb>,
    rng: &mut SplitMix64,
) {
    let pairs = genome.anatomy.limb_pairs as usize;
    if pairs == 0 || nodes.is_empty() {
        return;
    }

    let joint_shape = (rng.range_u32(0, 4)) as u8;
    let three_segment = genome.anatomy.limb_segments >= 3;
    let total_nodes = nodes.len();

    for p in 0..pairs {
        let node_idx = if total_nodes == 1 {
            0
        } else {
            ((p * total_nodes) / pairs.max(1)).min(total_nodes - 1)
        };
        let seg = &nodes[node_idx];
        let reach = genome.anatomy.limb_reach * scale * (0.86 + rng.next_f32() * 0.28);
        let forward_bias = match genome.topology {
            BodyTopology::RadialMedusa | BodyTopology::TensegrityWeb => 0.0,
            _ => (0.5 - (p as f32 / pairs.max(1) as f32)) * 22.0 * scale,
        };

        for side in [-1.0_f32, 1.0_f32] {
            if genome.symmetry == SymmetryMode::Asymmetric && rng.chance(0.28) {
                continue;
            }
            let forward = Vec2::from_angle(seg.angle);
            let right = forward.perp();
            let hip = seg.pos + right * (side * seg.width * 0.48);
            let foot = hip + right * (side * reach) + forward * forward_bias;
            limbs.push(ArticulatedLimb {
                node_idx,
                side,
                base_angle: if genome.topology == BodyTopology::RadialMedusa {
                    (p as f32 / pairs.max(1) as f32) * std::f32::consts::TAU
                } else {
                    0.0
                },
                hip_pos: hip,
                knee_pos: hip.lerp(foot, 0.36),
                ankle_pos: hip.lerp(foot, 0.72),
                foot_pos: foot,
                step_start: foot,
                step_target: foot,
                step_prog: 1.0,
                is_stepping: false,
                rest_reach: reach,
                rest_forward: forward_bias,
                joint_shape,
                three_segment,
                excite_knee: 0.0,
                excite_ankle: 0.0,
                excite_foot: 0.0,
                touch_offset: Vec2::ZERO,
                pitch_idx: (limbs.len() + node_idx) % 16,
                tethered_word_id: None,
                tether_timer: 0.0,
            });
        }
    }
}

fn build_tendrils(
    genome: &Genome,
    scale: f32,
    nodes: &[BodyNode],
    tendrils: &mut Vec<TendrilChain>,
) {
    let count = genome.anatomy.tendril_count as usize;
    let node_count = genome.anatomy.tendril_nodes.clamp(4, 9) as usize;
    if count == 0 || nodes.is_empty() {
        return;
    }

    let spacing = 12.0 * scale;
    for t in 0..count {
        let attach_node = match genome.topology {
            BodyTopology::RadialMedusa | BodyTopology::FractalLattice => (t + 1) % nodes.len(),
            _ => {
                if t < 2 {
                    0
                } else {
                    nodes.len() - 1
                }
            }
        };
        let attach = &nodes[attach_node];
        let side = if t % 2 == 0 { 1.0 } else { -1.0 };
        let base_angle_offset = match genome.topology {
            BodyTopology::RadialMedusa | BodyTopology::FractalLattice => {
                (t as f32 / count as f32) * std::f32::consts::TAU
            }
            _ => {
                if attach_node == 0 {
                    side * (0.42 + (t / 2) as f32 * 0.25)
                } else {
                    std::f32::consts::PI + side * (0.28 + (t / 2) as f32 * 0.24)
                }
            }
        };
        let side_offset = Vec2::new(0.0, side * attach.width * 0.25);
        let mut chain_nodes = Vec::with_capacity(node_count);
        for n in 0..node_count {
            let frac = n as f32 / node_count as f32;
            chain_nodes.push(TendrilNode {
                pos: attach.pos
                    + Vec2::from_angle(attach.angle + base_angle_offset) * (n as f32 * spacing),
                vel: Vec2::ZERO,
                box_size: (8.0 * scale) * (1.0 - frac * 0.45),
                excite: 0.0,
                pitch_idx: (t + n) % 16,
            });
        }
        tendrils.push(TendrilChain {
            is_antenna: false,
            attach_node,
            side_offset,
            base_angle_offset,
            spacing,
            nodes: chain_nodes,
        });
    }
}

/// Finite-length femur/tibia with a shorter tarsus. Planting holds the
/// world-space foot until a turn or acceleration exceeds geometric reach.
fn solve_arthropod(limb: &mut ArticulatedLimb, reach: f32, right: Vec2) {
    let femur = reach * 0.70;
    let tibia = reach * 0.61;
    let tarsus = reach * 0.15;
    let delta = limb.foot_pos - limb.hip_pos;
    let span = delta.length();
    let axis = if span > 0.0001 {
        delta / span
    } else {
        right * limb.side
    };
    let d = (span - tarsus).clamp((femur - tibia) + 0.001, femur + tibia - 0.001);
    let along = ((femur * femur - tibia * tibia + d * d) / (2.0 * d)).clamp(-femur, femur);
    let rise = (femur * femur - along * along).max(0.0).sqrt();
    limb.knee_pos = limb.hip_pos + axis * along + axis.perp() * (limb.side * rise);
    limb.ankle_pos = limb.hip_pos + axis * d;
    if span < d + tarsus - 0.001 || span > d + tarsus + 0.001 {
        limb.foot_pos = limb.ankle_pos + axis * tarsus;
    }
}

fn update_chain_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    dt_c: f32,
    phase: f32,
    coherent: bool,
) {
    let amp = if genome.topology == BodyTopology::SerpentineRibbon {
        5.6
    } else {
        1.8
    };
    let wave_step = if genome.topology == BodyTopology::SerpentineRibbon {
        0.78
    } else {
        0.55
    };

    let mut heading = -Vec2::from_angle(nodes[0].angle);
    for i in 1..nodes.len() {
        let prev_pos = nodes[i - 1].pos;
        let spacing = (nodes[i - 1].length + nodes[i].length) * 0.52;
        let delta = nodes[i].pos - prev_pos;
        let dir = delta.normalize_or_zero();
        let dir = if dir.length_squared() < 1e-4 {
            Vec2::new(1.0, 0.0)
        } else {
            dir
        };
        let dir = if coherent {
            // Follow the preceding chamber rather than folding over itself
            // when the head moves farther than a short waist in one update.
            let curvature = (phase * 0.67 - i as f32 * 0.42).sin()
                * if genome.topology == BodyTopology::SerpentineRibbon {
                    0.10
                } else {
                    0.045
                };
            let target = heading.rotate(curvature);
            let blend = if dir.dot(target) < 0.22 { 0.95 } else { 0.58 };
            heading = dir.lerp(target, blend).normalize_or_zero();
            heading
        } else {
            dir
        };
        let (flex, wave) = segment_motion(genome, i, phase);
        let lateral = dir.perp()
            * ((phase * genome.anatomy.oscillation_freq * 0.55 - i as f32 * wave_step).sin()
                * amp
                * flex
                + wave * nodes[i].length * 0.2);
        nodes[i].pos = prev_pos + dir * spacing + lateral * dt_c * 14.0;
        nodes[i].angle = (-dir.y).atan2(-dir.x) + nodes[i].local_angle + wave;
        nodes[i].excite = (nodes[i].excite - dt_c * 2.4).max(0.0);
    }
}

fn update_radial_nodes(genome: &Genome, nodes: &mut [BodyNode], dt_c: f32, phase: f32, scale: f32) {
    let center = nodes[0].pos;
    let base_angle = nodes[0].angle * 0.25 + phase * 0.22;
    let pulse = 1.0 + (phase * genome.anatomy.oscillation_freq).sin() * 0.18;
    let count = nodes.len().saturating_sub(1).max(1);
    let ring_r = 44.0 * scale * pulse;

    for (k, node) in nodes.iter_mut().enumerate().skip(1) {
        let (_, wave) = segment_motion(genome, k, phase);
        let ang = base_angle
            + ((k - 1) as f32 / count as f32) * std::f32::consts::TAU
            + segment_rest_angle(genome, k)
            + wave;
        let target = center + Vec2::from_angle(ang) * ring_r;
        node.pos = node.pos.lerp(target, (dt_c * 10.0).min(1.0));
        node.angle = ang;
        node.excite = (node.excite - dt_c * 2.4).max(0.0);
    }
}

fn update_dendrite_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    dt_c: f32,
    phase: f32,
    _scale: f32,
) {
    for i in 1..nodes.len() {
        let parent_idx = nodes[i].parent_idx.unwrap_or(0).min(i - 1);
        let p_pos = nodes[parent_idx].pos;
        let p_ang = nodes[parent_idx].angle;
        let (flex, wave) = segment_motion(genome, i, phase);
        let sway = (phase * genome.anatomy.oscillation_freq * 0.5 + i as f32 * 0.6).sin()
            * 0.14
            * (nodes[i].branch_level as f32)
            * flex
            + wave;
        let target_ang = if nodes[i].branch_level == 0 {
            let delta = nodes[i].pos - p_pos;
            let len = nodes[i].local_offset.length().max(18.0);
            let dir = delta.normalize_or_zero();
            let dir = if dir.length_squared() < 1e-4 {
                Vec2::new(-1.0, 0.0)
            } else {
                dir
            };
            nodes[i].pos = p_pos + dir * len;
            (-dir.y).atan2(-dir.x) + segment_rest_angle(genome, i) + wave
        } else {
            let world_ang = p_ang + nodes[i].local_angle + sway;
            let len = nodes[i].local_offset.length().max(12.0);
            let target = p_pos + Vec2::from_angle(world_ang) * len;
            nodes[i].pos = nodes[i].pos.lerp(target, (dt_c * 11.0).min(1.0));
            world_ang
        };
        nodes[i].angle = target_ang;
        nodes[i].excite = (nodes[i].excite - dt_c * 2.4).max(0.0);
    }
}

fn update_asymmetric_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    dt_c: f32,
    phase: f32,
    _scale: f32,
) {
    let spin = phase * 0.45 * (0.6 + genome.anatomy.asymmetry_bias.abs());
    for i in 1..nodes.len() {
        let parent_idx = nodes[i].parent_idx.unwrap_or(0).min(i - 1);
        let p_pos = nodes[parent_idx].pos;
        let p_ang = nodes[parent_idx].angle;
        let (flex, wave) = segment_motion(genome, i, phase);
        let jitter = (phase * 1.8 + i as f32 * 1.1).sin() * 0.12 * flex + wave;
        let target_offset = nodes[i].local_offset.rotate(p_ang + spin * 0.35 + jitter);
        let target = p_pos + target_offset;
        nodes[i].pos = nodes[i].pos.lerp(target, (dt_c * 8.5).min(1.0));
        nodes[i].angle = p_ang + nodes[i].local_angle + spin + wave;
        nodes[i].excite = (nodes[i].excite - dt_c * 2.4).max(0.0);
    }
}

fn update_fractal_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    dt_c: f32,
    phase: f32,
    _scale: f32,
) {
    let spin1 = phase * 0.42;
    let spin2 = -phase * 0.85 * genome.anatomy.oscillation_freq * 0.4;
    for i in 1..nodes.len() {
        let parent_idx = nodes[i].parent_idx.unwrap_or(0).min(i - 1);
        let p_pos = nodes[parent_idx].pos;
        let (flex, wave) = segment_motion(genome, i, phase);
        let spin = if nodes[i].branch_level == 1 {
            spin1
        } else {
            spin2
        } + wave;
        let breathe = 1.0 + (phase * 1.4 + nodes[i].branch_level as f32).sin() * 0.1 * flex;
        let target = p_pos + nodes[i].local_offset.rotate(spin) * breathe;
        nodes[i].pos = nodes[i].pos.lerp(target, (dt_c * 12.0).min(1.0));
        nodes[i].angle = nodes[i].local_angle + spin;
        nodes[i].excite = (nodes[i].excite - dt_c * 2.4).max(0.0);
    }
}

fn update_colony_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    links: &[ElasticLink],
    dt_c: f32,
    phase: f32,
    vel: Vec2,
) {
    let center = nodes[0].pos;
    for (i, node) in nodes.iter_mut().enumerate().skip(1) {
        let (flex, wave) = segment_motion(genome, i, phase);
        let orbit_ang = phase * 0.55 + (i as f32 * 1.7) + segment_rest_angle(genome, i) + wave;
        let swarm_drift = Vec2::from_angle(orbit_ang) * (18.0 * flex);
        let home = center + node.local_offset.rotate(phase * 0.25) + swarm_drift - vel * 0.04;
        let spring = (home - node.pos) * 5.2;
        node.vel = (node.vel + spring * dt_c) * (1.0 - dt_c * 3.8).max(0.0);
        node.pos += node.vel * dt_c;
        node.angle = lerp_angle(node.angle, orbit_ang, (dt_c * 4.0).min(1.0));
        node.excite = (node.excite - dt_c * 2.4).max(0.0);
    }
    relax_links(nodes, links, dt_c);
}

fn update_tensegrity_nodes(
    genome: &Genome,
    nodes: &mut [BodyNode],
    links: &[ElasticLink],
    dt_c: f32,
    phase: f32,
    vel: Vec2,
) {
    let center = nodes[0].pos;
    let roll = phase * 0.48 * genome.speed_mul + vel.length() * 0.002;
    let squash = 1.0 + (phase * genome.anatomy.oscillation_freq).sin() * 0.08;
    for (i, node) in nodes.iter_mut().enumerate().skip(1) {
        let (_, wave) = segment_motion(genome, i, phase);
        let rotated = node.local_offset.rotate(roll + wave);
        let target = center + Vec2::new(rotated.x * squash, rotated.y / squash);
        node.pos = node.pos.lerp(target, (dt_c * 9.5).min(1.0));
        node.angle = node.local_angle + roll + wave;
        node.excite = (node.excite - dt_c * 2.4).max(0.0);
    }
    relax_links(nodes, links, dt_c);
}

fn relax_links(nodes: &mut [BodyNode], links: &[ElasticLink], dt_c: f32) {
    for link in links {
        if link.a >= nodes.len() || link.b >= nodes.len() {
            continue;
        }
        let pa = nodes[link.a].pos;
        let pb = nodes[link.b].pos;
        let delta = pb - pa;
        let dist = delta.length().max(0.001);
        let diff = (dist - link.rest_len) / dist;
        let corr = delta * (diff * 0.45 * link.stiffness * (dt_c * 14.0).min(1.0));
        if link.a != 0 {
            nodes[link.a].pos += corr;
        }
        if link.b != 0 {
            nodes[link.b].pos -= corr;
        }
    }
}

#[inline]
pub fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}

#[cfg(test)]
mod development_tests {
    use super::*;

    #[test]
    fn distal_arms_mature_later_and_all_reach_adult_expression() {
        assert!(expression(1.17, 4, 90) < expression(1.17, 0, 90));
        assert!((expression(1.38, 4, 255) - 1.0).abs() < 1e-5);
        assert!((expression(1.38, 0, 0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn whiskers_and_tentacles_solve_to_different_positions_without_rewriting_dna() {
        let mut first = Genome::from_seed(123);
        first.morph.appendages.truncate(1);
        let a = &mut first.morph.appendages[0];
        a.side = 1;
        a.segment = 0;
        a.kind = 1;
        a.joints = 6;
        let mut second = first.clone();
        second.morph.appendages[0].kind = 7;
        let copy = first.morph.clone();
        let mut rigs = [
            BodyRig::from_genome(&first, Vec2::ZERO, 1.0),
            BodyRig::from_genome(&second, Vec2::ZERO, 1.0),
        ];
        let mut contact = Vec::with_capacity(32);
        for (rig, genome) in rigs.iter_mut().zip([&first, &second]) {
            rig.enable_development(genome);
            for frame in 0..240 {
                rig.update_kinematics_into(
                    genome,
                    1.0 / 60.0,
                    frame as f32 * 0.05,
                    Vec2::ZERO,
                    1.22,
                    &mut contact,
                );
                assert!(rig.tendrils[0]
                    .nodes
                    .iter()
                    .all(|node| node.pos.is_finite()));
            }
        }
        assert_eq!(first.morph, copy);
        let [a, b] = rigs.map(|rig| rig.tendrils[0].nodes.last().unwrap().pos);
        assert!(a.distance(b) > 5.0, "{a:?} vs {b:?}");
    }

    #[test]
    fn chamber_genes_move_real_appendage_roots_and_set_link_compliance() {
        let mut g = Genome::from_seed(51);
        g.morph.appendages.truncate(1);
        g.morph.appendages[0].kind = 1;
        g.morph.appendages[0].segment = 0;
        g.morph.appendages[0].side = 3;
        g.morph.segments[0].attach = 255;
        for segment in &mut g.morph.segments {
            segment.membrane = 0;
        }
        let mut rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.0);
        let before = rig.links[0].stiffness;
        rig.enable_development(&g);
        let after = rig.links[0].stiffness;
        assert!(after < before);
        rig.enable_development(&g);
        assert_eq!(after, rig.links[0].stiffness);
        let mut landed = Vec::new();
        rig.update_kinematics_into(&g, 1.0 / 60.0, 0.0, Vec2::ZERO, 1.0, &mut landed);
        let root = rig.tendrils[0].nodes[0].pos;
        let chamber = &rig.nodes[0];
        assert!(
            (root.distance(chamber.pos) - socket_shift(&g.morph.segments[0], chamber.length)).abs()
                < 0.001
        );
        assert!(root.distance(chamber.pos) > 4.0);
    }

    #[test]
    fn same_dna_grows_without_losing_nodes_or_appendages() {
        let g = Genome::from_founding_id(17);
        let mut rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.0);
        let dimensions = (rig.nodes.len(), rig.limbs.len(), rig.tendrils.len());
        rig.enable_development(&g);
        let mut landed = Vec::with_capacity(32);
        rig.update_kinematics_into(&g, 1.0 / 60.0, 0.0, Vec2::ZERO, 1.0, &mut landed);
        let width = rig.nodes[0].width;
        for frame in 0..180 {
            rig.update_kinematics_into(
                &g,
                1.0 / 60.0,
                frame as f32 * 0.05,
                Vec2::new(40.0, 0.0),
                1.38,
                &mut landed,
            );
            assert!(rig.nodes.iter().all(|node| node.pos.is_finite()));
            assert!(landed.capacity() == 32);
        }
        assert!(rig.nodes[0].width > width * 1.2);
        assert_eq!(
            dimensions,
            (rig.nodes.len(), rig.limbs.len(), rig.tendrils.len())
        );
    }

    #[test]
    fn arthropod_joints_keep_bone_lengths_with_planting_and_no_flight_footsteps() {
        use crate::microfauna::Form;
        for form in Form::PRISM {
            let g = Form::generate(form, 8114);
            let mut rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.0);
            let mut landed = Vec::new();
            let mut count = 0;
            for f in 0..240 {
                let angle = f as f32 * 0.005;
                rig.update_kinematics_into(
                    &g,
                    1.0 / 60.0,
                    angle * 10.0,
                    Vec2::from_angle(angle) * 62.0,
                    1.0,
                    &mut landed,
                );
                count += landed.len();
                for l in &rig.limbs {
                    let reach = l.rest_reach.max(1.0);
                    assert!((l.hip_pos.distance(l.knee_pos) - reach * 0.70).abs() < 0.015);
                    assert!((l.knee_pos.distance(l.ankle_pos) - reach * 0.61).abs() < 0.015);
                    assert!((l.ankle_pos.distance(l.foot_pos) - reach * 0.15).abs() < 0.015);
                }
            }
            assert_eq!(count == 0, form.airborne(), "{form:?} has {count} contacts");
        }
    }
}
