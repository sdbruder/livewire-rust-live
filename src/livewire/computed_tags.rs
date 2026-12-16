//! Tagged computed properties: values cached under tags are invalidated together when a tag is
//! flushed.

use std::sync::atomic::{AtomicI64, Ordering};

use livewire::component;
use livewire::{LivewireComponent, LivewireError};

/// Counts how many times the cached label actually ran.
static CACHED_EVALUATIONS: AtomicI64 = AtomicI64::new(0);

/// Counts how many times the persisted label actually ran.
static PERSISTED_EVALUATIONS: AtomicI64 = AtomicI64::new(0);

/// A counter whose two computed labels carry cache tags.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.computed-tags")]
pub struct ComputedTags {
    /// The number the user can move; the tags keep the labels stable across updates.
    pub count: i64,
}

#[component]
impl ComputedTags {
    /// Cached under two tags and the component name; flushing either tag recomputes it.
    #[livewire(computed(cache, seconds = 60, tags("stats", "posts")))]
    pub fn cached_label(&self) -> String {
        let count = CACHED_EVALUATIONS.fetch_add(1, Ordering::Relaxed) + 1;
        format!("cached-{count}")
    }

    /// Persisted under the component ID and the `posts` tag.
    #[livewire(computed(persist, seconds = 60, tags("posts")))]
    pub fn persisted_label(&self) -> String {
        let count = PERSISTED_EVALUATIONS.fetch_add(1, Ordering::Relaxed) + 1;
        format!("persisted-{count}")
    }

    /// Moves the component state; the cached labels stay until a tag is flushed.
    pub fn bump(&mut self) {
        self.count += 1;
    }

    /// Invalidates every cached computed value tagged `posts`.
    pub async fn flush_posts(&mut self) -> Result<(), LivewireError> {
        livewire::computed::flush_tags(["posts"])
            .await
            .map_err(|error| LivewireError::Database {
                message: error.to_string(),
            })
    }
}
