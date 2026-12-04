# Laravel for Rust example

The integration host for **livewire·rust**: one page that mounts every capability of the crate, and
the tests behind it.

## The feature lab

`/` is a page component with fifteen numbered sections: typed state and actions, validation, URL and
session state, events, effects (JSON, async, renderless, awaited, `xjs`), nesting with reactive props
and slots, lazy loading, islands, teleport and persist, model references, pagination, uploads,
streaming, and pages with guards. Each section names the mechanism it proves.

A deployed copy runs at <https://livewire-rust-example.bruder.com.br/>; `deploy/` holds the unit, the
vhost, and the runbook.

The schema is two tables: `users` and `posts` (`posts.user_id` references `users.id`). The `Post`
model declares `#[belongs_to] user: BelongsTo<User>`, and `User` declares
`#[has_many] posts: HasMany<Post>`; the lab's model and pagination sections read those rows.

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
