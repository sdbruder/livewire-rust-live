// Tagged computed properties: the cached key includes each tag's generation, and flushing a tag
// invalidates every value that carries it.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.computed-tags")]
pub struct ComputedTags {
    pub count: i64,
}

#[component]
impl ComputedTags {
    #[livewire(computed(cache, seconds = 60, tags("stats", "posts")))]
    pub fn cached_label(&self) -> String {
        format!("cached-{}", next_evaluation())
    }

    #[livewire(computed(persist, seconds = 60, tags("posts")))]
    pub fn persisted_label(&self) -> String {
        format!("persisted-{}", next_evaluation())
    }

    pub async fn flush_posts(&mut self) -> Result<(), LivewireError> {
        livewire::computed::flush_tags(["posts"]).await
    }
}
