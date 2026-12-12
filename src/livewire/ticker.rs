//! A component with islands: an action inside one asks for that island's fragment, not the page's
//! markup.

use livewire::LivewireComponent;
use livewire::component;
use livewire::component::{Component, ComponentContext};

/// A counter whose regions are islands, each with a different rule.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.ticker")]
pub struct Ticker {
    /// The number every island reads.
    pub count: i64,
}

#[component]
impl Ticker {
    /// Adds one, which the island that contains the button re-renders alone.
    pub fn tick(&mut self) {
        self.count += 1;
    }

    /// Adds one and streams the `feed` island while the action runs.
    pub fn stream_feed(&mut self, context: &mut ComponentContext) {
        self.count += 1;
        let _ = self.stream_island(context, "feed", "morph");
    }
}
