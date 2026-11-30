//! Local atomicity only. Does not manufacture authoritative CAS/audit success.
use std::sync::{Arc, RwLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CellError {
    Unavailable,
    Stale,
    AuthorityUnavailable,
}
/// A loaded Arc remains immutable and alive across subsequent complete swaps.
pub(crate) struct SnapshotCell<T> {
    active: RwLock<Option<Arc<T>>>,
}
impl<T> SnapshotCell<T> {
    pub(crate) fn new() -> Self {
        Self {
            active: RwLock::new(None),
        }
    }
    pub(crate) fn initialize(
        &self,
        candidate: Arc<T>,
        ports: &AuthorityPorts,
    ) -> Result<(), CellError> {
        let mut active = self.active.write().map_err(|_| CellError::Unavailable)?;
        if active.is_some() {
            return Err(CellError::Stale);
        }
        ports.commit_cas_and_audit()?;
        *active = Some(candidate);
        Ok(())
    }
    pub(crate) fn load(&self) -> Result<Arc<T>, CellError> {
        self.active
            .read()
            .map_err(|_| CellError::Unavailable)?
            .as_ref()
            .cloned()
            .ok_or(CellError::Unavailable)
    }
    /// Call the authoritative port while holding the local writer lock. Until
    /// that port succeeds, the old complete snapshot is retained unchanged.
    pub(crate) fn replace(
        &self,
        expected: &Arc<T>,
        candidate: Arc<T>,
        ports: &AuthorityPorts,
    ) -> Result<(), CellError> {
        let mut active = self.active.write().map_err(|_| CellError::Unavailable)?;
        let actual = active.as_ref().ok_or(CellError::Unavailable)?;
        if !Arc::ptr_eq(actual, expected) {
            return Err(CellError::Stale);
        }
        ports.commit_cas_and_audit()?;
        *active = Some(candidate);
        Ok(())
    }
}
/// No production CAS/audit adapter exists in DEV-06. There is deliberately no
/// production constructor for a successful authority receipt or READY state.
pub struct AuthorityPorts {
    #[cfg(test)]
    synthetic_success: bool,
}
impl AuthorityPorts {
    pub fn unavailable() -> Self {
        Self {
            #[cfg(test)]
            synthetic_success: false,
        }
    }
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            synthetic_success: true,
        }
    }
    fn commit_cas_and_audit(&self) -> Result<(), CellError> {
        #[cfg(test)]
        if self.synthetic_success {
            return Ok(());
        }
        Err(CellError::AuthorityUnavailable)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejection_preserves_complete_previous_snapshot_and_old_readers() {
        let cell = SnapshotCell::new();
        let original = Arc::new((1, "old whole snapshot"));
        *cell.active.write().unwrap() = Some(original.clone());
        let candidate = Arc::new((2, "new whole snapshot"));
        assert_eq!(
            cell.replace(&original, candidate.clone(), &AuthorityPorts::unavailable()),
            Err(CellError::AuthorityUnavailable)
        );
        assert!(Arc::ptr_eq(&cell.load().unwrap(), &original));
        // Explicit synthetic authority for the local mechanism test only.
        cell.replace(
            &original,
            candidate.clone(),
            &AuthorityPorts {
                synthetic_success: true,
            },
        )
        .unwrap();
        assert!(Arc::ptr_eq(&cell.load().unwrap(), &candidate));
        assert_eq!(*original, (1, "old whole snapshot"));
        assert_eq!(
            cell.replace(
                &original,
                Arc::new((3, "stale")),
                &AuthorityPorts {
                    synthetic_success: true
                }
            ),
            Err(CellError::Stale)
        );
    }
    #[test]
    fn no_initial_snapshot_and_poisoned_writer_are_unavailable() {
        let cell = SnapshotCell::<()>::new();
        assert_eq!(cell.load().unwrap_err(), CellError::Unavailable);
        let _ = std::panic::catch_unwind(|| {
            let _guard = cell.active.write().unwrap();
            panic!("synthetic poison");
        });
        assert_eq!(cell.load().unwrap_err(), CellError::Unavailable);
    }
}
