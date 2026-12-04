![Laravel Rust User](banners/laravel-rust-user.png)

# Laravel Rust User

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-user?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-user/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-user/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-user/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-user?style=flat-square)](LICENSE.md)

A ready-made `User` model for [Laravel for Rust](https://laravel.com/rust). It's the users table the jeffersongoncalves starter kits share, and it comes with:

- the `users` migration (status, profile columns, custom fields)
- a `User` model that derives `Authenticatable`, so it logs in through the session guard
- an `ActiveUsers` provider that keeps inactive users out and logs them out
- a cached user count that resets when a user is created or deleted

Rust port of [jeffersongoncalves/laravel-user](https://github.com/jeffersongoncalves/laravel-user).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-user = { git = "https://github.com/jeffersongoncalves/laravel-rust-user" }
```

```rust
use laravel_rust_user::{ActiveUsers, UserServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(UserServiceProvider);
    })
    .with_auth(|auth, _| {
        auth.session::<ActiveUsers>();
    })
```

Run `migrate`. The crate creates the `users` table, so skip it when your app already has one.

## Columns

| Column | Notes |
|---|---|
| `status` | `true` by default. `false` keeps the user out |
| `name`, `email` | the email is unique and is the login field |
| `email_verified_at` | nullable |
| `password`, `remember_token` | never serialized |
| `avatar_url`, `locale`, `theme_color` | profile settings |
| `custom_fields` | JSON |

## Usage

```rust
use laravel_rust_user::User;

let mut ada = User::register("Ada", "ada@acme.com", "secret-pass").await?; // hashes the password
ada.mark_email_as_verified().await?;
ada.change_password("new-pass").await?;  // ends older sessions and remember cookies
ada.deactivate().await?;                 // logged out on the next request
ada.activate().await?;

let found = User::find_by_email("ada@acme.com").await?;
let active = User::active().count().await?;
let total = User::cached_count().await?; // cached under "users_count"
```

In handlers, read the user from the guard with `Auth<User>`:

```rust
async fn me(auth: laravel::auth::Auth<User>) -> laravel::Result<String> {
    Ok(auth.user().await?.map_or("guest".into(), |user| user.name))
}
```

## Differences from the PHP package

- **No inheritance.** In PHP the app's `App\Models\User` extends the package model. In Rust you use `laravel_rust_user::User` as it is. If you need your own fields or relations, copy the model into your app.
- **Inactive users can't log in.** `ActiveUsers` filters on `status`, both at login and on every request.
- **Fewer tables.** The PHP migration also creates `password_reset_tokens` and `sessions`; Laravel for Rust ships its own session table.
- **No factory.** Use `User::register` in tests.
- **Count cache through events.** The observer that cleared `users_count` is a listener on the model's `Created` and `Deleted` events.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
