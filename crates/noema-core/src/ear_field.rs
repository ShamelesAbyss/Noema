//! Geometry-dependent reception for simulated signals, with head fallback.
//! This is not a propagation, microphone, or binaural audio solver.
use crate::{anatomy::BodyRig, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reception {
    pub chain: Option<usize>,
    pub chamber: usize,
    pub gain: f32,
}

impl Default for Reception {
    fn default() -> Self {
        Self {
            chain: None,
            chamber: 0,
            gain: 1.,
        }
    }
}

/// Select the strongest physical antenna tip using its current solved axis
/// and proximity to the source. Invalid or absent poses retain head hearing.
pub fn sample(rig: &BodyRig, source: Vec2) -> Reception {
    let Some(head) = rig.nodes.first().filter(|n| n.pos.is_finite()) else {
        return Reception::default();
    };
    if !source.is_finite() {
        return Reception::default();
    }
    let head_distance = source.distance(head.pos);
    rig.tendrils
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            if !c.is_antenna || c.attach_node >= rig.nodes.len() {
                return None;
            }
            let root = c.nodes.first()?.pos;
            let tip = c.nodes.last()?.pos;
            let axis = (tip - root).normalize_or_zero();
            if !root.is_finite() || !tip.is_finite() || axis == Vec2::ZERO {
                return None;
            }
            let angle = axis.dot((source - tip).normalize_or_zero()).clamp(-1., 1.);
            let proximity = ((head_distance - source.distance(tip)) / 140.).clamp(-0.35, 0.35);
            let gain = (0.87 + angle * 0.17 + proximity * 0.22).clamp(0.72, 1.12);
            gain.is_finite().then_some(Reception {
                chain: Some(i),
                chamber: c.attach_node,
                gain,
            })
        })
        .max_by(|a, b| a.gain.total_cmp(&b.gain))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microfauna::Form;
    #[test]
    fn a_rotated_physical_tip_reacts_to_a_different_source_without_new_genes() {
        let genome = Form::Moth.generate(61);
        let mut rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.);
        let i = rig.tendrils.iter().position(|c| c.is_antenna).unwrap();
        for (index, chain) in rig.tendrils.iter_mut().enumerate() {
            chain.is_antenna = index == i;
        }
        let c = &mut rig.tendrils[i];
        let base = c.nodes.first().unwrap().pos;
        c.nodes.last_mut().unwrap().pos = base + Vec2::new(70., 0.);
        let ahead = sample(&rig, base + Vec2::new(180., 0.));
        let behind = sample(&rig, base - Vec2::new(180., 0.));
        assert_eq!(ahead.chain, Some(i));
        assert!(ahead.gain > behind.gain + 0.18);
        let c = &mut rig.tendrils[i];
        c.nodes.last_mut().unwrap().pos = base - Vec2::new(70., 0.);
        assert!(
            sample(&rig, base + Vec2::new(180., 0.)).gain
                < sample(&rig, base - Vec2::new(180., 0.)).gain
        );
        rig.tendrils[i].is_antenna = false;
        assert_eq!(sample(&rig, base), Reception::default());
        assert_eq!(sample(&rig, Vec2::new(f32::NAN, 0.)), Reception::default());
    }
}
