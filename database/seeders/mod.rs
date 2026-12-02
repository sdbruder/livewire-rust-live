use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Post, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let ada = create!(User::factory() {
        name: "Ada Lovelace",
        email: "ada@example.com",
    })
    .await?;

    let grace = create!(User::factory() {
        name: "Grace Hopper",
        email: "grace@example.com",
    })
    .await?;

    let posts = [
        (
            &ada,
            "Typed models catch schema mistakes at compile time",
            "A Post model maps each Rust field to a column. Compare a column to the wrong type and the build fails before the query runs.",
        ),
        (
            &ada,
            "Queries are just Rust expressions",
            "Filters and ordering use typed columns such as Post::id.desc(), so column names are not strings that can silently drift.",
        ),
        (
            &grace,
            "Relationships are eager loaded, never lazy",
            "Loading a post with .with(Post::user) runs one query for the posts and one for their authors. Nothing is fetched by accident.",
        ),
        (
            &grace,
            "Views are Jinja templates",
            "Handlers return a view with the data it needs. Every value is HTML escaped unless it is explicitly marked safe.",
        ),
    ];

    for (user, title, body) in posts {
        create!(Post { user, title, body }).await?;
    }

    Ok(())
}
