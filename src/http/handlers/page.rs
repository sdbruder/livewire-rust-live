//! A page component's route: the component's own view renders the document.

use std::sync::Arc;

use laravel::container::Inject;
use laravel::http::Response;
use laravel::view::Html;
use livewire::ComponentRegistry;
use livewire::component::Params;
use serde_json::{Map, json};

/// Answers with the feature lab: one page component that mounts every other demo.
pub async fn lab(registry: Inject<Arc<ComponentRegistry>>) -> Response {
    let html = livewire::page::render_page(&registry, "lab-page", Params::default())
        .expect("the lab page renders");

    Response::new(Html::raw(html))
}

/// Answers with the `page-demo` component rendered as a page.
pub async fn page_demo(registry: Inject<Arc<ComponentRegistry>>) -> Response {
    let params = Params::Named(Map::from_iter([("title".to_owned(), json!("A page component"))]));
    let html = livewire::page::render_page(&registry, "page-demo", params).expect("the page component renders");

    Response::new(Html::raw(html))
}
