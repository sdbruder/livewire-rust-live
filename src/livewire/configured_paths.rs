//! Components whose views live in configured component locations and namespaces.

use livewire::{LivewireComponent, component};

/// A component whose view name resolves through `component_locations`.
#[derive(Default, LivewireComponent)]
#[livewire(view = "located-card")]
pub struct LocatedCard {
    /// The number the card shows.
    pub count: i64,
}

#[component]
impl LocatedCard {
    /// Adds one, so an update resolves the location-backed view again.
    pub fn increment(&mut self) {
        self.count += 1;
    }
}

/// A component whose view name resolves through `component_namespaces`.
#[derive(Default, LivewireComponent)]
#[livewire(view = "configured::card")]
pub struct NamespacedCard {
    /// The number the card shows.
    pub count: i64,
}

#[component]
impl NamespacedCard {
    /// Adds one, so an update resolves the namespaced view again.
    pub fn increment(&mut self) {
        self.count += 1;
    }
}
