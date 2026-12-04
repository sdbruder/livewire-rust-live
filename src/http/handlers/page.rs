//! A page component's route: the component's own view renders the document.

use std::sync::Arc;

use laravel::container::Inject;
use laravel::view::{View, view};
use livewire::ComponentRegistry;
use livewire::component::Params;
use serde_json::{Map, json};

/// Answers with the feature lab: one page component that mounts every other demo.
pub async fn lab(registry: Inject<Arc<ComponentRegistry>>) -> View {
    let fragment = livewire::page::render_page(&registry, "lab-page", Params::default())
        .expect("the lab page renders");

    // The component renders the fragment; the layout wraps it, as upstream's page components are
    // wrapped, so an update morphs the fragment and never the document.
    view(
        "layouts.app",
        json!({"title": "Feature lab", "content": fragment}),
    )
}

/// Answers with the `page-demo` component rendered as a page.
pub async fn page_demo(registry: Inject<Arc<ComponentRegistry>>) -> View {
    let params = Params::Named(Map::from_iter([("title".to_owned(), json!("A page component"))]));
    let fragment = livewire::page::render_page(&registry, "page-demo", params).expect("the page component renders");

    view(
        "layouts.app",
        json!({"title": "A page component", "content": fragment}),
    )
}
