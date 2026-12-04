use laravel::prelude::*;

use crate::http::handlers::{home, livewire, posts};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/posts", posts::index);
    route.get("/posts/{post}", posts::show);
    route.get("/livewire/counter", livewire::counter);

    route.fallback(async || laravel::abort(404));
}
