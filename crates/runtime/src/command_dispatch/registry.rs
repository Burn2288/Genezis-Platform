//! Registry implementation in preparation: private, dependency-independent index
//! and snapshot algorithms. Domain descriptors/policy/handler seams are not yet
//! wired; these helpers confer no registration or execution authority.
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum IndexError {
    DuplicateKey,
    GenerationConflict,
    Unavailable,
}

/// Construct completely off-slot. Even an identical duplicate rejects the whole
/// candidate, rather than silently replacing the first descriptor's binding.
struct IndexCandidate<K, V> {
    entries: BTreeMap<K, V>,
}
impl<K: Ord, V> IndexCandidate<K, V> {
    fn build(entries: impl IntoIterator<Item = (K, V)>) -> Result<Self, IndexError> {
        let mut candidate = BTreeMap::new();
        for (key, value) in entries {
            match candidate.entry(key) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(value);
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    return Err(IndexError::DuplicateKey);
                }
            }
        }
        Ok(Self { entries: candidate })
    }
}

/// G is the owner's exact ordered generation type, not a machine-integer cap.
/// No session, actor, grant, proof or current revocation snapshot is stored here.
struct IndexSnapshot<K, V, G> {
    generation: G,
    entries: BTreeMap<K, V>,
}
impl<K: Ord, V, G> IndexSnapshot<K, V, G> {
    fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key)
    }
    fn ordered_entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter()
    }
}

/// Internal algorithm only. Future approved composition must validate trusted
/// descriptor/schema/handler/port bindings BEFORE forming this candidate and
/// gate production publication separately. This is not a public activate API.
struct SnapshotSlot<K, V, G> {
    current: RwLock<Arc<IndexSnapshot<K, V, G>>>,
}
impl<K: Ord, V, G: Ord> SnapshotSlot<K, V, G> {
    fn new(candidate: IndexCandidate<K, V>, generation: G) -> Self {
        Self {
            current: RwLock::new(Arc::new(IndexSnapshot {
                generation,
                entries: candidate.entries,
            })),
        }
    }
    fn snapshot(&self) -> Result<Arc<IndexSnapshot<K, V, G>>, IndexError> {
        self.current
            .read()
            .map(|value| Arc::clone(&value))
            .map_err(|_| IndexError::Unavailable)
    }
    fn publish(
        &self,
        expected: &G,
        next: G,
        candidate: IndexCandidate<K, V>,
    ) -> Result<(), IndexError> {
        let mut current = self.current.write().map_err(|_| IndexError::Unavailable)?;
        if &current.generation != expected || next <= current.generation {
            return Err(IndexError::GenerationConflict);
        }
        let complete = Arc::new(IndexSnapshot {
            generation: next,
            entries: candidate.entries,
        });
        *current = complete;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Key = (u8, &'static str, u128);
    fn entry(id: &'static str) -> (Key, &'static str) {
        ((2, id, 1), id)
    }
    fn candidate(ids: &[&'static str]) -> IndexCandidate<Key, &'static str> {
        IndexCandidate::build(ids.iter().map(|id| entry(id))).unwrap()
    }
    #[test]
    fn complete_key_never_normalizes_or_uses_nearest_version() {
        let slot = SnapshotSlot::new(
            IndexCandidate::build([
                ((2, "child", 1), "first"),
                ((2, "child", 3), "third"),
                ((1, "child", 1), "other-manifest"),
                ((2, "Child", 1), "case-distinct"),
                ((2, "child", u128::MAX), "large-exact-test-key"),
            ])
            .unwrap(),
            1u32,
        );
        let selected = slot.snapshot().unwrap();
        assert_eq!(selected.get(&(2, "child", 1)), Some(&"first"));
        assert_eq!(selected.get(&(1, "child", 1)), Some(&"other-manifest"));
        assert_eq!(selected.get(&(2, "Child", 1)), Some(&"case-distinct"));
        assert_eq!(selected.get(&(2, "child", 2)), None);
        assert_eq!(
            selected.get(&(2, "child", u128::MAX)),
            Some(&"large-exact-test-key")
        );
        assert_eq!(selected.get(&(2, "unknown", 1)), None);
    }
    #[test]
    fn any_duplicate_rejects_candidate_without_changing_live_snapshot() {
        let slot = SnapshotSlot::new(candidate(&["original"]), 1u32);
        let before = slot.snapshot().unwrap();
        for values in [["same", "same"], ["same", "different-policy"]] {
            let result = IndexCandidate::build([
                ((2, "duplicate", 1), values[0]),
                ((2, "duplicate", 1), values[1]),
            ]);
            assert_eq!(result.err(), Some(IndexError::DuplicateKey));
            assert!(Arc::ptr_eq(&before, &slot.snapshot().unwrap()));
            assert_eq!(
                slot.snapshot().unwrap().get(&(2, "original", 1)),
                Some(&"original")
            );
        }
    }
    #[test]
    fn stale_or_nonadvancing_activation_keeps_exact_old_snapshot() {
        let slot = SnapshotSlot::new(candidate(&["old"]), 10u32);
        let before = slot.snapshot().unwrap();
        for (expected, next) in [(9, 11), (10, 10), (10, 9)] {
            assert_eq!(
                slot.publish(&expected, next, candidate(&["new"])),
                Err(IndexError::GenerationConflict)
            );
            assert!(Arc::ptr_eq(&before, &slot.snapshot().unwrap()));
        }
    }
    #[test]
    fn old_selection_survives_atomic_whole_generation_replacement() {
        let slot = SnapshotSlot::new(candidate(&["old"]), 1u32);
        let draining = slot.snapshot().unwrap();
        slot.publish(&1, 2, candidate(&["new-a", "new-b"])).unwrap();
        let current = slot.snapshot().unwrap();
        assert_eq!(draining.generation, 1);
        assert_eq!(draining.get(&(2, "old", 1)), Some(&"old"));
        assert_eq!(draining.get(&(2, "new-a", 1)), None);
        assert_eq!(current.generation, 2);
        assert_eq!(current.entries.len(), 2);
        assert_eq!(current.get(&(2, "old", 1)), None);
    }
    #[test]
    fn candidate_input_order_does_not_change_canonical_iteration() {
        let left = SnapshotSlot::new(candidate(&["z", "a", "m"]), 1u32);
        let right = SnapshotSlot::new(candidate(&["a", "m", "z"]), 1u32);
        assert_eq!(
            left.snapshot()
                .unwrap()
                .ordered_entries()
                .collect::<Vec<_>>(),
            right
                .snapshot()
                .unwrap()
                .ordered_entries()
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn concurrent_publish_from_one_expected_generation_has_one_winner() {
        let slot = Arc::new(SnapshotSlot::new(candidate(&["old"]), 1u32));
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = ["left", "right"]
            .into_iter()
            .map(|id| {
                let slot = Arc::clone(&slot);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let ready = candidate(&[id]);
                    barrier.wait();
                    slot.publish(&1, 2, ready)
                })
            })
            .collect();
        let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| **r == Err(IndexError::GenerationConflict))
                .count(),
            1
        );
        let current = slot.snapshot().unwrap();
        assert_eq!(current.generation, 2);
        assert_eq!(current.entries.len(), 1);
        assert_eq!(current.get(&(2, "old", 1)), None);
    }
}
