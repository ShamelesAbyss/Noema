//! An inspectable signal graph derived from the visible circuit traces.
//! Simulated activation is not an electrical model.
use crate::{circuit::Circuit, BodyRig, Vec2};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const MAX_HOPS: u16 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Contact {
    pub chamber: usize,
    pub uv: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Route {
    pub ports: [usize; 2],
    pub bridge: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Network {
    pub contacts: Vec<Contact>,
    pub routes: Vec<Route>,
}

pub fn project(node: &crate::BodyNode, uv: Vec2) -> Vec2 {
    let axis = Vec2::from_angle(node.angle);
    node.pos + axis * (uv.x * node.length * 0.48) + axis.perp() * (uv.y * node.width * 0.45)
}

impl Network {
    pub fn build(circuits: &[Circuit], rig: &BodyRig) -> Self {
        let mut network = Self::default();
        let mut unique = BTreeMap::new();
        let mut routes = BTreeSet::new();
        for (chamber, circuit) in circuits.iter().take(rig.nodes.len()).enumerate() {
            for trace in &circuit.traces {
                let [a, b] = trace.ends.map(|uv| {
                    // Quantize only identity, so intended joints weld despite small
                    // trig rounding; retain the first visible coordinate for drawing.
                    let key = (
                        chamber,
                        (uv.x * 4096.).round() as i32,
                        (uv.y * 4096.).round() as i32,
                    );
                    *unique.entry(key).or_insert_with(|| {
                        let id = network.contacts.len();
                        network.contacts.push(Contact { chamber, uv });
                        id
                    })
                });
                insert_route(&mut routes, a, b, false);
            }
        }
        for link in &rig.links {
            let (Some(a), Some(b)) = (rig.nodes.get(link.a), rig.nodes.get(link.b)) else {
                continue;
            };
            if let (Some(x), Some(y)) = (
                network.nearest(rig, b.pos, Some(link.a)),
                network.nearest(rig, a.pos, Some(link.b)),
            ) {
                insert_route(&mut routes, x, y, true);
            }
        }
        network.routes = routes.into_iter().collect();
        network
    }

    pub fn contact_pos(&self, rig: &BodyRig, port: usize) -> Option<Vec2> {
        let c = self.contacts.get(port)?;
        Some(project(rig.nodes.get(c.chamber)?, c.uv))
    }

    pub fn nearest(&self, rig: &BodyRig, point: Vec2, chamber: Option<usize>) -> Option<usize> {
        if !point.is_finite() {
            return None;
        }
        self.contacts
            .iter()
            .enumerate()
            .filter(|(_, c)| chamber.is_none_or(|i| c.chamber == i))
            .filter_map(|(i, _)| Some((i, (self.contact_pos(rig, i)? - point).length_squared())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub fn arrival_hops(&self, source: usize, cross_bridges: bool) -> Vec<Option<u16>> {
        let mut hops = vec![None; self.contacts.len()];
        let Some(start) = hops.get_mut(source) else {
            return hops;
        };
        *start = Some(0);
        let mut neighbors = vec![Vec::new(); self.contacts.len()];
        for edge in &self.routes {
            let [a, b] = edge.ports;
            if a < neighbors.len() && b < neighbors.len() && (!edge.bridge || cross_bridges) {
                neighbors[a].push(b);
                neighbors[b].push(a);
            }
        }
        let mut queue = VecDeque::from([(source, 0)]);
        while let Some((from, depth)) = queue.pop_front() {
            if depth >= MAX_HOPS {
                continue;
            }
            for &to in &neighbors[from] {
                if hops[to].is_none() {
                    hops[to] = Some(depth + 1);
                    queue.push_back((to, depth + 1));
                }
            }
        }
        hops
    }

    pub fn chamber_stats(&self, chamber: usize) -> (usize, usize, usize) {
        let contacts = self
            .contacts
            .iter()
            .filter(|p| p.chamber == chamber)
            .count();
        let mut traces = 0;
        let mut bridges = 0;
        for route in &self.routes {
            if route
                .ports
                .iter()
                .any(|&id| self.contacts.get(id).is_some_and(|p| p.chamber == chamber))
            {
                if route.bridge {
                    bridges += 1;
                } else {
                    traces += 1;
                }
            }
        }
        (contacts, traces, bridges)
    }
}

fn insert_route(routes: &mut BTreeSet<Route>, a: usize, b: usize, bridge: bool) {
    if a != b {
        routes.insert(Route {
            ports: [a.min(b), a.max(b)],
            bridge,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microfauna::Form;

    #[test]
    fn routed_light_obeys_components_bridge_toggle_and_hop_cap() {
        let mut n = Network {
            contacts: (0..90)
                .map(|i| Contact {
                    chamber: usize::from(i >= 3),
                    uv: Vec2::ZERO,
                })
                .collect(),
            routes: (0..88)
                .map(|i| Route {
                    ports: [i, i + 1],
                    bridge: i == 2,
                })
                .collect(),
        };
        n.routes.push(Route {
            ports: [0, 2],
            bridge: false,
        });
        assert_eq!(
            &n.arrival_hops(0, false)[..5],
            &[Some(0), Some(1), Some(1), None, None]
        );
        let yes = n.arrival_hops(0, true);
        assert_eq!(yes[3], Some(2));
        assert_eq!(yes[65], Some(MAX_HOPS));
        assert_eq!(yes[66], None);
        assert_eq!(yes[89], None);
        assert!(n.arrival_hops(usize::MAX, true).iter().all(Option::is_none));
    }

    #[test]
    fn welded_contacts_and_bridges_match_rendered_anatomy() {
        for form in Form::PRISM {
            let g = form.generate(7021);
            let rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.);
            let circuits: Vec<_> = g
                .morph
                .segments
                .iter()
                .enumerate()
                .map(|(i, gene)| Circuit::generate(g.seed, i, gene))
                .collect();
            let n = Network::build(&circuits, &rig);
            assert_eq!(n, Network::build(&circuits, &rig));
            assert!(n.contacts.len() < circuits.iter().map(|c| c.traces.len() * 2).sum::<usize>());
            assert!(n.routes.iter().any(|e| e.bridge));
            for edge in &n.routes {
                let [a, b] = edge.ports.map(|i| n.contacts[i].chamber);
                if edge.bridge {
                    assert!(rig
                        .links
                        .iter()
                        .any(|l| (l.a, l.b) == (a, b) || (l.a, l.b) == (b, a)));
                } else {
                    assert_eq!(a, b);
                }
            }
            for id in 0..n.contacts.len() {
                assert!(n.contact_pos(&rig, id).is_some_and(|p| p.is_finite()));
            }
        }
    }
}
