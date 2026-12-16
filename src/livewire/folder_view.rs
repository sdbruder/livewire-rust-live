//! A component whose view lives inside an emoji-named directory, upstream's multi-file shape.

use livewire::{LivewireComponent, component};

/// A counter whose view file is `livewire/⚡folder-view/folder-view.livewire`.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.folder-view")]
pub struct FolderView {
    /// The number the card shows.
    pub count: i64,
}

#[component]
impl FolderView {
    /// Adds one, so an update resolves the emoji-directory view again.
    pub fn increment(&mut self) {
        self.count += 1;
    }
}
