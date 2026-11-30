use crate::cell::{AuthorityPorts, CellError, SnapshotCell};
use std::sync::{Arc, Barrier};
#[test]
fn cross_two_initializers_publish_exactly_one_complete_snapshot() {
    for _ in 0..64 {
        let cell = Arc::new(SnapshotCell::new());
        let gate = Arc::new(Barrier::new(3));
        let writers: Vec<_> = (1..=2)
            .map(|id| {
                let cell = cell.clone();
                let gate = gate.clone();
                std::thread::spawn(move || {
                    gate.wait();
                    cell.initialize(Arc::new((id, id ^ 0x55aa)), &AuthorityPorts::synthetic())
                })
            })
            .collect();
        gate.wait();
        let results: Vec<_> = writers.into_iter().map(|t| t.join().unwrap()).collect();
        assert!(results.iter().filter(|r| r.is_ok()).count() == 1);
        assert!(
            results
                .iter()
                .filter(|r| matches!(r, Err(CellError::Stale)))
                .count()
                == 1
        );
        let actual = cell.load().unwrap();
        assert!(actual.1 == actual.0 ^ 0x55aa);
    }
}
#[test]
fn cross_two_replacements_from_same_arc_have_one_winner_and_one_stale() {
    for _ in 0..64 {
        let cell = Arc::new(SnapshotCell::new());
        let old = Arc::new((0usize, 0x55aausize));
        cell.initialize(old.clone(), &AuthorityPorts::synthetic())
            .unwrap();
        let gate = Arc::new(Barrier::new(3));
        let writers: Vec<_> = (1..=2)
            .map(|id| {
                let cell = cell.clone();
                let gate = gate.clone();
                let expected = old.clone();
                std::thread::spawn(move || {
                    gate.wait();
                    cell.replace(
                        &expected,
                        Arc::new((id, id ^ 0x55aa)),
                        &AuthorityPorts::synthetic(),
                    )
                })
            })
            .collect();
        gate.wait();
        let results: Vec<_> = writers.into_iter().map(|t| t.join().unwrap()).collect();
        assert!(results.iter().filter(|r| r.is_ok()).count() == 1);
        assert!(
            results
                .iter()
                .filter(|r| matches!(r, Err(CellError::Stale)))
                .count()
                == 1
        );
        let actual = cell.load().unwrap();
        assert!(actual.1 == actual.0 ^ 0x55aa);
        assert!(*old == (0, 0x55aa));
    }
}
