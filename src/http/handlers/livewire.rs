//! The pages that render Livewire components.

use laravel::prelude::*;
use laravel::view::View;

/// Renders the counter page, which embeds the `counter` component.
pub async fn counter() -> View {
    view("livewire.counter-page", ())
}

/// Renders the same component twice, which proves a `@script` block runs once per page.
/// Renders a parent that passes a reactive prop to a child.
pub async fn nested() -> View {
    view("livewire.nested-page", ())
}

/// Renders a component whose block is an island.
pub async fn ticker() -> View {
    view("livewire.ticker-page", ())
}

/// Renders a lazy component, whose first render is its placeholder.
pub async fn deferred() -> View {
    view("livewire.deferred-page", ())
}

/// Renders a component whose state is a form object.
pub async fn profile() -> View {
    view("livewire.profile-page", ())
}

pub async fn counter_pair() -> View {
    view("livewire.counter-pair", ())
}
