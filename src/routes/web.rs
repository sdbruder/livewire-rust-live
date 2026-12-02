use laravel::prelude::*;

use crate::http::handlers::{home, posts};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/posts", posts::index);
    route.get("/posts/{post}", posts::show);

    route.fallback(async || laravel::abort(404));
}
