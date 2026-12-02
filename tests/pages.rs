use app::models::{Post, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    app.get("/").await.assert_ok().assert_see("Laravel for Rust example");
}

#[laravel::test]
async fn the_posts_page_lists_posts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    create!(Post {
        user: &user,
        title: "Hello from a test",
        body: "Body",
    })
    .await?;

    app.get("/posts").await.assert_ok().assert_see("Hello from a test");

    Ok(())
}

#[laravel::test]
async fn the_post_page_shows_its_author(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Ada Lovelace",
    })
    .await?;

    let post = create!(Post {
        user: &user,
        title: "Related rows",
        body: "Body",
    })
    .await?;

    app.get(&format!("/posts/{}", post.id))
        .await
        .assert_ok()
        .assert_see("Ada Lovelace");

    Ok(())
}
