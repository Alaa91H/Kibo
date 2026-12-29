//! GTK-free state for background provider availability probes.

/// Identifies one background availability probe: provider, provider+URL
/// scope and sequence. The sequence keeps a late result from matching a new
/// probe for the same provider and scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProbeToken {
    id: String,
    scope: String,
    seq: u64,
}

impl ProbeToken {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// True when the token belongs to `id` at the current configured `scope`.
    pub(crate) fn matches_current(&self, id: &str, scope: &str) -> bool {
        self.id == id && self.scope == scope
    }
}

/// Result of one background provider availability probe.
pub(crate) struct ProviderProbeEvent {
    pub token: ProbeToken,
    pub result: Result<(), String>,
}

/// Owns the probe sequence and the one pending probe. Clearing drops the
/// pending token; the next `start` gets a new sequence, so old replies stay
/// stale.
#[derive(Default)]
pub(crate) struct ProbeTracker {
    next_seq: u64,
    pending: Option<ProbeToken>,
}

impl ProbeTracker {
    /// Start a probe unless one is already pending.
    pub(crate) fn start(&mut self, id: &str, scope: &str) -> Option<ProbeToken> {
        if self.pending.is_some() {
            return None;
        }
        self.next_seq = self.next_seq.wrapping_add(1);
        let token = ProbeToken {
            id: id.to_string(),
            scope: scope.to_string(),
            seq: self.next_seq,
        };
        self.pending = Some(token.clone());
        Some(token)
    }

    pub(crate) fn pending(&self) -> Option<&ProbeToken> {
        self.pending.as_ref()
    }

    /// True only for the exact pending token at the current scope.
    pub(crate) fn matches_result(&self, token: &ProbeToken, current_scope: &str) -> bool {
        self.pending.as_ref() == Some(token) && current_scope == token.scope
    }

    /// Drop the pending probe after completion, reset or private-mode cleanup.
    pub(crate) fn clear(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests;
