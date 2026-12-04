//! A list that pages through posts with the framework's paginator.

use laravel::Result;
use livewire::LivewireComponent;
use livewire::component;
use serde::{Deserialize, Serialize};

use crate::models::Post;

/// How many rows a page holds.
const PER_PAGE: u64 = 2;

/// One row of the list, which is what the component keeps rather than the model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Row {
    /// The post's id.
    pub id: i64,
    /// The post's title.
    pub title: String,
}

/// A page of posts, with the actions that move between pages.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.post-list")]
pub struct PostList {
    /// The page the browser is on, which the URL carries.
    #[livewire(url(as = "page", use = "push", always_show = true))]
    pub page: i64,
    /// The rows of the current page.
    pub posts: Vec<Row>,
    /// The last page that exists.
    pub last_page: i64,
}

#[component]
impl PostList {
    /// Keeps the page inside the pages that exist.
    pub fn mount(&mut self) {
        self.page = self.page.max(1);
        self.last_page = self.last_page.max(1);
    }

    /// Moves to `page`, clamped to the range that exists.
    pub async fn go(&mut self, page: i64) {
        self.page = page.clamp(1, self.last_page.max(1));
        self.load().await.ok();
    }

    /// Moves to the next page, when there is one.
    pub async fn next(&mut self) {
        self.go(self.page + 1).await;
    }

    /// Moves to the previous page, when there is one.
    pub async fn previous(&mut self) {
        self.go(self.page - 1).await;
    }

    /// Fetches the current page from the database.
    async fn load(&mut self) -> Result<()> {
        let paginator = Post::query()
            .order_by(Post::id.desc())
            .paginate(PER_PAGE)
            .page(self.page as u64)
            .await?;

        self.posts = paginator
            .items()
            .iter()
            .map(|post| Row {
                id: post.id,
                title: post.title.clone(),
            })
            .collect();
        self.last_page = paginator.last_page() as i64;

        Ok(())
    }
}
