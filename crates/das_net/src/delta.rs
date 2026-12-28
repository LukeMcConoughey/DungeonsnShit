//! Snapshot compression against a baseline the client has confirmed.

use das_sim::{EntitySnap, HeroView, RunPhase, SimEvent, Snapshot};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Snapshots kept as possible baselines: about two seconds.
const HISTORY: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotPacket {
    pub tick: u32,
    pub baseline: Option<u32>,
    pub depth: u32,
    pub phase: RunPhase,
    pub me: Option<HeroView>,
    pub removed: Vec<u32>,
    pub changed: Vec<EntitySnap>,
    /// Decorative events since the previous snapshot. Fine to lose.
    pub events: Vec<SimEvent>,
}

/// Recent snapshots by tick.
#[derive(Debug, Default)]
pub struct History(VecDeque<Snapshot>);

impl History {
    pub fn push(&mut self, snap: Snapshot) {
        if self.0.len() == HISTORY {
            self.0.pop_front();
        }
        self.0.push_back(snap);
    }

    #[must_use]
    pub fn get(&self, tick: u32) -> Option<&Snapshot> {
        self.0.iter().rev().find(|s| s.tick == tick)
    }

    #[must_use]
    pub fn latest(&self) -> Option<&Snapshot> {
        self.0.back()
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Snapshot> {
        self.0.iter()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[must_use]
pub fn diff(base: Option<&Snapshot>, snap: &Snapshot, events: Vec<SimEvent>) -> SnapshotPacket {
    let old = base.map_or(&[][..], |b| &b.entities[..]);
    let mut removed = Vec::new();
    let mut changed = Vec::new();
    // Both lists are sorted by id, so one merge pass is enough.
    let mut i = 0;
    for e in &snap.entities {
        while i < old.len() && old[i].id < e.id {
            removed.push(old[i].id);
            i += 1;
        }
        if i < old.len() && old[i].id == e.id {
            if old[i] != *e {
                changed.push(*e);
            }
            i += 1;
        } else {
            changed.push(*e);
        }
    }
    removed.extend(old[i..].iter().map(|e| e.id));
    SnapshotPacket {
        tick: snap.tick,
        baseline: base.map(|b| b.tick),
        depth: snap.depth,
        phase: snap.phase,
        me: snap.me.clone(),
        removed,
        changed,
        events,
    }
}

/// Rebuilds the full snapshot. `None` when the baseline is no longer held, in
/// which case the client simply waits for one it can use.
#[must_use]
pub fn apply(history: &History, packet: &SnapshotPacket) -> Option<Snapshot> {
    let base = match packet.baseline {
        Some(t) => &history.get(t)?.entities[..],
        None => &[],
    };
    let mut entities = Vec::with_capacity(base.len() + packet.changed.len());
    let mut changed = packet.changed.iter().peekable();
    for e in base {
        while let Some(c) = changed.next_if(|c| c.id < e.id) {
            entities.push(*c);
        }
        if let Some(c) = changed.next_if(|c| c.id == e.id) {
            entities.push(*c);
        } else if packet.removed.binary_search(&e.id).is_err() {
            entities.push(*e);
        }
    }
    entities.extend(changed.copied());
    Some(Snapshot {
        tick: packet.tick,
        depth: packet.depth,
        phase: packet.phase,
        me: packet.me.clone(),
        entities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use das_rules::Pcg32;
    use das_sim::{EntityKind, Pose};

    fn entity(id: u32, x: u16) -> EntitySnap {
        EntitySnap {
            id,
            kind: EntityKind::Monster(0),
            at: [x, 0],
            facing: 0,
            health: 255,
            pose: Pose::Idle,
            progress: 0,
            status: 0,
            elite: false,
            title: 0,
            strain: 0,
            size: 6,
        }
    }

    #[test]
    fn any_two_snapshots_round_trip() {
        let mut rng = Pcg32::new(5, 5);
        let mut make = |tick| Snapshot {
            tick,
            entities: (0..60)
                .filter_map(|id| {
                    let present = rng.chance(0.6);
                    let x = rng.below(3) as u16;
                    present.then(|| entity(id, x))
                })
                .collect(),
            ..Default::default()
        };
        for _ in 0..300 {
            let (a, b) = (make(1), make(2));
            let mut history = History::default();
            history.push(a.clone());
            assert_eq!(apply(&history, &diff(Some(&a), &b, vec![])).as_ref(), Some(&b));
            assert_eq!(apply(&history, &diff(None, &b, vec![])).as_ref(), Some(&b));
        }
    }

    #[test]
    fn missing_baseline_is_not_guessed() {
        let a = Snapshot { tick: 9, ..Default::default() };
        let b = Snapshot { tick: 11, ..Default::default() };
        assert_eq!(apply(&History::default(), &diff(Some(&a), &b, vec![])), None);
    }
}
