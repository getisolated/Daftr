use std::time::Duration;

/// Rythme des échanges. Les tests le raccourcissent.
#[derive(Debug, Clone, Copy)]
pub struct CloudTiming {
    /// Attente après une modification locale, pour regrouper la frappe.
    pub debounce: Duration,
    /// Réception, fenêtre active.
    pub active: Duration,
    /// Réception, fenêtre en arrière-plan.
    pub idle: Duration,
    /// Premier délai après un échec.
    pub retry_min: Duration,
    /// Délai maximal après des échecs répétés.
    pub retry_max: Duration,
    /// Attente entre deux lectures d'une liaison en cours.
    pub link_poll: Duration,
    /// Renouvellement du QR code. Chaque QR code reste accepté deux fois cette durée.
    pub link_rotation: Duration,
    /// Durée de validité d'un lien à coller, et d'un QR code affiché.
    pub link_lifetime: Duration,
}

impl Default for CloudTiming {
    fn default() -> Self {
        Self {
            debounce: Duration::from_secs(2),
            active: Duration::from_secs(30),
            idle: Duration::from_secs(5 * 60),
            retry_min: Duration::from_secs(30),
            retry_max: Duration::from_secs(10 * 60),
            link_poll: Duration::from_secs(1),
            link_rotation: Duration::from_secs(30),
            link_lifetime: Duration::from_secs(10 * 60),
        }
    }
}

impl CloudTiming {
    /// Délai après `failures` échecs de suite : doublé à chaque fois, borné.
    pub(super) fn retry(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.retry_min
            .checked_mul(1_u32 << doublings)
            .map_or(self.retry_max, |delay| delay.min(self.retry_max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_space_out_from_30_seconds_to_10_minutes() {
        let timing = CloudTiming::default();
        let delays: Vec<u64> = (1..=6).map(|n| timing.retry(n).as_secs()).collect();
        assert_eq!(delays, [30, 60, 120, 240, 480, 600]);
        assert_eq!(timing.retry(u32::MAX).as_secs(), 600);
    }
}
