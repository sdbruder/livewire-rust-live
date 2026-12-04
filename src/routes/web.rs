use laravel::prelude::*;

use crate::http::handlers::{livewire, page};

pub fn routes(route: &mut Router) {
    // The feature lab is the application: one page over every capability.
    route.get("/", page::lab);
    route.get("/livewire/counter", livewire::counter);
    // A form submission that failed validation re-renders the same page, so the route answers POST too.
    route.post("/livewire/counter", livewire::counter);
    route.get("/livewire/counter-pair", livewire::counter_pair);
    route.get("/livewire/profile", livewire::profile);
    route.get("/livewire/deferred", livewire::deferred);
    route.get("/livewire/ticker", livewire::ticker);
    route.get("/livewire/nested", livewire::nested);
    route.get("/livewire/post-list", livewire::post_list);
    route.get("/livewire/post-card", livewire::post_card);
    route.get("/livewire/upload", livewire::upload);
    route.get("/livewire/streamer", livewire::streamer);
    // The published links still name the old path.
    route.get("/livewire/lab", page::lab);
    route.get("/livewire/page-demo", page::page_demo);

    route.fallback(async || laravel::abort(404));
}
