use laravel::prelude::*;
use laravel::view::View;

use crate::models::Post;

pub async fn index() -> laravel::Result<View> {
    let posts = Post::query().order_by(Post::id.desc()).get().await?;

    Ok(view("posts.index", data! { posts }))
}

pub async fn show(Params(id): Params<i64>) -> laravel::Result<View> {
    let post = Post::query().with(Post::user).find_or_fail(id).await?;

    Ok(view("posts.show", data! { post }))
}
