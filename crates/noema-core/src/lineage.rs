//! A bounded ancestry walk. Missing parents are never regenerated from a seed.
use crate::{Genome, GenomeOrigin};
use std::collections::{HashSet, VecDeque};

pub(crate) fn parents(genome: &Genome) -> [Option<u64>; 2] {
    match genome.origin {
        GenomeOrigin::Mutated { parent_seed, .. } => [Some(parent_seed), None],
        GenomeOrigin::Crossbred { parent_a, parent_b } if parent_a == parent_b => {
            [Some(parent_a), None]
        }
        GenomeOrigin::Crossbred { parent_a, parent_b } => [Some(parent_a), Some(parent_b)],
        _ => [None, None],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineageEdge {
    pub child_seed: u64,
    pub parent_seed: u64,
    pub depth: u8,
    pub parent_present: bool,
    pub traversed_before: bool,
}

pub fn ancestry<'a>(
    root: &'a Genome,
    find: impl Fn(u64) -> Option<&'a Genome>,
) -> Vec<LineageEdge> {
    let mut frontier = VecDeque::from([(root, 0_u8)]);
    let mut seen = HashSet::from([root.seed]);
    let mut edges = Vec::new();
    while let Some((child, depth)) = frontier.pop_front() {
        if depth >= 5 {
            continue;
        }
        for seed in parents(child).into_iter().flatten() {
            if edges.len() >= 24 {
                return edges;
            }
            let next = find(seed).filter(|g| g.seed == seed);
            let traversed_before = !seen.insert(seed);
            edges.push(LineageEdge {
                child_seed: child.seed,
                parent_seed: seed,
                depth: depth + 1,
                parent_present: next.is_some(),
                traversed_before,
            });
            if !traversed_before {
                if let Some(parent) = next {
                    frontier.push_back((parent, depth + 1));
                }
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unresolved_parents_have_edges_but_no_invented_records() {
        let a = Genome::from_seed(101);
        let b = Genome::from_seed(102);
        let c = Genome::crossbreed(&a, &b, 103);
        let edges = ancestry(&c, |seed| (seed == a.seed).then_some(&a));
        assert_eq!(edges.len(), 2);
        assert!(edges
            .iter()
            .any(|e| e.parent_seed == 101 && e.parent_present));
        assert!(edges
            .iter()
            .any(|e| e.parent_seed == 102 && !e.parent_present));
        assert!(edges.iter().all(|e| e.child_seed == 103 && e.depth == 1));
    }

    #[test]
    fn cycles_are_bounded_and_same_line_crossbreeding_is_one_parent() {
        let mut a = Genome::from_seed(101);
        let b = Genome::crossbreed(&a, &a, 103);
        a.origin = GenomeOrigin::Mutated {
            parent_seed: 103,
            rate: 0.2,
        };
        let edges = ancestry(&b, |seed| match seed {
            101 => Some(&a),
            103 => Some(&b),
            _ => None,
        });
        assert_eq!(edges.len(), 2);
        assert!(edges[1].traversed_before);
    }
}
