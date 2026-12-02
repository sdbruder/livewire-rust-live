# Laravel for Rust example

A minimal Laravel for Rust application with three server-rendered pages. It is the
Rust half of a side-by-side comparison with a PHP Laravel application.

## The three pages

| Page | Path | What it shows |
| --- | --- | --- |
| Static | `/` | Renders a Jinja view. No database access. |
| Single table | `/posts` | `Post::query().order_by(Post::id.desc()).get()` |
| Related table | `/posts/{post}` | `Post::query().with(Post::user).find_or_fail(id)` |

The schema is two tables: `users` and `posts` (`posts.user_id` references `users.id`).
The `Post` model declares `#[belongs_to] user: BelongsTo<User>`, and `User` declares
`#[has_many] posts: HasMany<Post>`.

## Requirements

- Rust 1.99 or later (`rustup default stable`)
- The Laravel CLI 0.3.0 (`curl -fsSL https://laravel.com/install.sh | sh`)
- SQLite (bundled by the `database-sqlite` Cargo feature; no server needed)

## Setup

```shell
laravel migrate
laravel db:seed
laravel serve
```

Then open <http://127.0.0.1:8000>.

`laravel` must be the new Laravel CLI from `~/.laravel/bin`, not the Herd or Composer
`laravel/installer` binary. If `which -a laravel` lists those first, call
`~/.laravel/bin/laravel` directly.

## Commands

| Task | Command |
| --- | --- |
| Migrate | `laravel migrate` / `laravel migrate:fresh` |
| Seed | `laravel db:seed` |
| Serve | `laravel serve` |
| Routes | `laravel route:list` |
| Tests | `cargo test` |
| Format | `cargo fmt` |
| Lint | `cargo clippy --all-targets` |

## Layout

- `src/routes/web.rs` — route definitions.
- `src/http/handlers/` — `home` and `posts` handlers.
- `src/models/post.rs`, `src/models/user.rs` — models.
- `database/migrations/` — users, cache, jobs, and posts tables.
- `database/seeders/mod.rs` — two authors and four posts.
- `resources/views/` — Jinja templates (`layouts/app.html`, `home.html`, `posts/*`).

The starter's Inertia + React + Vite frontend is still present but unused by these
pages; the example renders server-side views only.
