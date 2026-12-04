//! The pages that render Livewire components.

use laravel::prelude::*;
use laravel::view::View;

/// Renders the counter page, which embeds the `counter` component.
pub async fn counter() -> View {
    view("livewire.counter-page", ())
}
