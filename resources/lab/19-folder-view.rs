// The view name has no emoji; the file on disk sits in an emoji-named directory:
// resources/views/livewire/⚡folder-view/folder-view.livewire
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.folder-view")]
pub struct FolderView {
    pub count: i64,
}

#[component]
impl FolderView {
    pub fn increment(&mut self) {
        self.count += 1;
    }
}
