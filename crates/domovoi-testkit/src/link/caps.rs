//! Capability objects over a fake link: the narrow views a test hands to the
//! engine's dependency structures (ADR 0023). They are the [`any_caps`](super::any_caps)
//! adapters over the scripted fake, so a test cannot widen one object into another.

use std::sync::Arc;

use domovoi_core::ports::{ActionCaps, EvidenceCaps, HostObservation, PackageCaps, UnitCaps};

use super::FakeAgentLink;
use super::any_caps::{
    action_caps_of, base_of, evidence_caps_of, observer_of_any, package_caps_of,
};

/// The capabilities package installation needs, all over one scripted fake.
pub fn package_caps(link: Arc<FakeAgentLink>) -> PackageCaps {
    package_caps_of(link)
}

/// The capabilities unit identity reads and restarts need: the scripted fake for presence, the
/// session and the journal, and `relay` for the unit calls themselves.
pub fn unit_caps(link: Arc<FakeAgentLink>, relay: Arc<crate::unit::FakeUnitRelay>) -> UnitCaps {
    let (probe, observer, journal) = base_of(link);
    UnitCaps {
        probe,
        observer,
        journal,
        relay,
    }
}

/// The capabilities the action services need, all over one scripted fake.
pub fn action_caps(link: Arc<FakeAgentLink>) -> ActionCaps {
    action_caps_of(link)
}

/// The capabilities evidence collection needs, all over one scripted fake.
pub fn evidence_caps(link: Arc<FakeAgentLink>) -> EvidenceCaps {
    evidence_caps_of(link)
}

/// A single catalogue capability over the scripted fake, for the narrow `HostCatalog`
/// view that needs no read capability.
pub fn observer_of(link: Arc<FakeAgentLink>) -> Arc<dyn HostObservation> {
    observer_of_any(link)
}
