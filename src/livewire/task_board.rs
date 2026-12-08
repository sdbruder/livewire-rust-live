//! A searchable, sortable, paginated table over the posts: the admin-list pattern.
//!
//! Every control writes its state to the URL, the first render loads through `wire:init`, and each
//! filter or order change runs the same async query. The component keeps rows, not models, so the
//! snapshot stays small.

use laravel::Result;
use livewire::component;
use livewire::synthesizers::Paginator;
use livewire::{LivewireComponent, WithPagination};
use serde::{Deserialize, Serialize};

use crate::models::Post;

/// How many rows a page holds.
const PER_PAGE: u64 = 4;

/// One row of the table.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Row {
    /// The post's id.
    pub id: i64,
    /// The post's title.
    pub title: String,
}

/// A searchable, sortable, paginated list, with its state in the URL.
#[derive(Default, LivewireComponent)]
#[livewire(view = "livewire.task-board")]
pub struct TaskBoard {
    /// The title filter, kept in `?search=`.
    #[livewire(url)]
    pub search: String,
    /// `newest`, `oldest`, or `title`, kept in `?sort=`.
    #[livewire(url)]
    pub sort: String,
    /// The page, kept in `?page=`.
    #[livewire(url(as = "page", use = "push", always_show = true))]
    pub page: i64,
    /// The rows of the current page and how many pages exist.
    #[livewire(synth(livewire::synthesizers::Paginator<Row>))]
    pub paginator: Paginator<Row>,
}

#[component(paginate)]
impl TaskBoard {
    /// Keeps the state inside the values the query understands.
    pub fn mount(&mut self) {
        if self.sort.is_empty() {
            self.sort = "newest".to_owned();
        }
        self.page = self.page.max(1);
        self.paginator.last_page = self.paginator.last_page.max(1);
    }

    /// Runs on the first render through `wire:init`, and after every filter or order change.
    ///
    /// The body is async because the query is: the framework awaits it before it renders, so the
    /// template always reads rows that already exist.
    pub async fn reload(&mut self) -> Result<(), livewire::error::LivewireError> {
        self.page = 1;
        self.load()
            .await
            .map_err(|error| livewire::error::LivewireError::Database {
                message: error.to_string(),
            })
    }

    /// Fetches the current page from the database.
    async fn load(&mut self) -> Result<()> {
        let mut query = Post::query();
        let term = self.search.trim();
        if !term.is_empty() {
            query = query.filter(Post::title.like(format!("%{term}%")));
        }

        let query = match self.sort.as_str() {
            "oldest" => query.order_by(Post::id.asc()),
            "title" => query.order_by(Post::title.asc()),
            _ => query.order_by(Post::id.desc()),
        };

        let paginator = query.paginate(PER_PAGE).page(self.page as u64).await?;

        self.paginator = Paginator {
            items: paginator
                .items()
                .iter()
                .map(|post| Row {
                    id: post.id,
                    title: post.title.clone(),
                })
                .collect(),
            last_page: paginator.last_page() as i64,
        };

        Ok(())
    }
}

#[livewire::__private::async_trait]
impl WithPagination for TaskBoard {
    fn page(&self) -> i64 {
        self.page
    }

    fn last_page(&self) -> i64 {
        self.paginator.last_page
    }

    fn set_page(&mut self, page: i64) {
        self.page = page;
    }

    async fn load_page(&mut self) -> livewire::component::Result<()> {
        self.load()
            .await
            .map_err(|error| livewire::error::LivewireError::Database {
                message: error.to_string(),
            })
    }
}
