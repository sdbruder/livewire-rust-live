# Deploying the feature lab

The lab runs at <https://livewire-rust-example.bruder.com.br/> on `host.bruder.com.br`
(ssh alias `host.bruder.com.br`, user `sergio`; Ubuntu 24.04, aarch64): one static Rust binary behind nginx, with the wildcard certificate that host
already holds for `*.bruder.com.br`.

## Build

The host has no Rust toolchain and 4 GB of RAM, so the binary is cross-built here:

```sh
rustup target add aarch64-unknown-linux-musl
cargo zigbuild --release --target aarch64-unknown-linux-musl
# target/aarch64-unknown-linux-musl/release/laravel-rust
```

A musl build has no glibc to match; `cargo zigbuild` supplies the linker.

## Files the binary reads at runtime

The application lives in `/var/www/livewire-rust-example`, with a symlink at
`~/livewire-rust-example` for convenience. The service's `WorkingDirectory` is the real path.

| Path | Why |
| --- | --- |
| `resources/views/**` | the Jinja templates, including every `.livewire` view |
| `database/{migrations,schema,seeders}` | `migrate`, `db:seed` |
| `storage/app/**` | the SQLite database and the temporary uploads |
| `.env` | `APP_KEY`, `DATABASE_URL`, `SERVER_HOST`, `SERVER_PORT` (8191) |

## Install

```sh
ssh host.bruder.com.br
sudo mkdir -p /var/www/livewire-rust-example && sudo chown sergio:sergio /var/www/livewire-rust-example
mkdir -p /var/www/livewire-rust-example/{bin,storage/app/private/livewire-tmp}
ln -sfn /var/www/livewire-rust-example ~/livewire-rust-example   # the familiar path
# from the client:
rsync -a target/aarch64-unknown-linux-musl/release/laravel-rust host.bruder.com.br:/var/www/livewire-rust-example/bin/app
rsync -a resources/views host.bruder.com.br:/var/www/livewire-rust-example/resources/
rsync -a database/{migrations,schema,seeders} host.bruder.com.br:/var/www/livewire-rust-example/database/

# on the host: create .env (below), then
./bin/app migrate:fresh --force && ./bin/app db:seed --force
sudo cp deploy/livewire-rust-example.service /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now livewire-rust-example
sudo cp deploy/livewire-rust-example.nginx.conf /etc/nginx/sites-available/livewire-rust-example.bruder.com.br.conf
sudo ln -sf /etc/nginx/sites-available/livewire-rust-example.bruder.com.br.conf /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
```

`.env`, mode 600:

```sh
APP_NAME="Livewire Rust Feature Lab"
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:...            # openssl rand -base64 32
APP_URL=https://livewire-rust-example.bruder.com.br
LOG_CHANNEL=stderr
DB_CONNECTION=sqlite
DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc
SESSION_DRIVER=cookie
SESSION_LIFETIME=120
SERVER_HOST=127.0.0.1
SERVER_PORT=8191
```

## Two things the deployment forces

- **Trust the proxy.** nginx terminates TLS, so the application must read the forwarded scheme:
  `middleware.trust_proxies(["127.0.0.1", "::1"])` in `with_middleware`. Without it a page records
  an `http://` origin, and every update is refused as cross-origin.
- **Write the key yourself.** `key:generate` boots the providers first, and the Livewire provider
  refuses to boot without a key; create `APP_KEY` with `openssl rand -base64 32`.

## Verify

```sh
curl -sS -o /dev/null -w '%{http_code}\n' https://livewire-rust-example.bruder.com.br/
curl -sS -o /dev/null -w '%{http_code} -> %{redirect_url}\n' http://livewire-rust-example.bruder.com.br/
```

Then open the page and press through the sections: the lazily loaded view fills in, the JSON
button shows its value, the island ticks, the teleported dialog mounts on the body, and the browser
console stays clean.
