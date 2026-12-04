//! The pages that render Livewire components.

use laravel::prelude::*;
use laravel::view::View;

/// Renders the counter page, which embeds the `counter` component.
pub async fn counter() -> View {
    view("livewire.counter-page", ())
}

/// Renders the same component twice, which proves a `@script` block runs once per page.
pub async fn counter_pair() -> View {
    view("livewire.counter-pair", ())
}
