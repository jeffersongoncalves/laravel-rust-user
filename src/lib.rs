//! A ready-made `User` model for Laravel for Rust.
//!
//! The `users` table the jeffersongoncalves starter kits share (status, profile columns, custom
//! fields), a session-login user that derives `Authenticatable`, a provider that keeps inactive
//! users out, and a cached user count kept fresh on create and delete.

use laravel::auth::{Authenticatable, RememberToken, UserProvider};
use laravel::container::Registrar;
use laravel::db::Json;
use laravel::event::Event;
use laravel::foundation::ServiceProvider;
use laravel::hash::PasswordHash;
use laravel::model::{Created, Deleted, create, model, update};
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

/// Cache key of [`User::cached_count`]; forgotten whenever a user is created or deleted.
pub const USERS_COUNT_CACHE_KEY: &str = "users_count";

#[model(table = "users")]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    /// Inactive users (`false`) can't log in through [`ActiveUsers`].
    #[default]
    pub status: bool,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub avatar_url: Option<String>,
    pub custom_fields: Option<Json<Value>>,
    pub locale: Option<String>,
    pub theme_color: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    /// Create an active user, hashing `password`.
    ///
    /// # Errors
    ///
    /// Fails when the email is taken or hashing fails.
    pub async fn register(name: &str, email: &str, password: &str) -> laravel::Result<Self> {
        create!(User {
            name: name.to_owned(),
            email: email.to_owned(),
            email_verified_at: None,
            password: laravel::hash::make(password).await?,
            remember_token: None,
            avatar_url: None,
            custom_fields: None,
            locale: None,
            theme_color: None,
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_by_email(email: &str) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::email.eq(email)).first().await
    }

    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.status
    }

    #[must_use]
    pub const fn has_verified_email(&self) -> bool {
        self.email_verified_at.is_some()
    }

    /// # Errors
    ///
    /// Fails when the write fails.
    pub async fn mark_email_as_verified(&mut self) -> laravel::Result<()> {
        update!(self {
            email_verified_at: Some(Timestamp::now()),
        })
        .await?;
        Ok(())
    }

    /// Let the user log in again.
    ///
    /// # Errors
    ///
    /// Fails when the write fails.
    pub async fn activate(&mut self) -> laravel::Result<()> {
        update!(self { status: true }).await?;
        Ok(())
    }

    /// Keep the user out: [`ActiveUsers`] stops finding them, which also logs out their sessions.
    ///
    /// # Errors
    ///
    /// Fails when the write fails.
    pub async fn deactivate(&mut self) -> laravel::Result<()> {
        update!(self { status: false }).await?;
        Ok(())
    }

    /// Hash and store a new password. Sessions and remember cookies made before stop working.
    ///
    /// # Errors
    ///
    /// Fails when hashing or the write fails.
    pub async fn change_password(&mut self, password: &str) -> laravel::Result<()> {
        let hash = laravel::hash::make(password).await?;
        update!(self { password: hash }).await?;
        Ok(())
    }

    /// The number of users, cached for a day under [`USERS_COUNT_CACHE_KEY`] (for dashboards).
    ///
    /// # Errors
    ///
    /// Fails when the cache or the query fails.
    pub async fn cached_count() -> laravel::Result<u64> {
        laravel::cache::remember(USERS_COUNT_CACHE_KEY, 24.hours(), || async {
            Self::query().count().await
        })
        .await
    }

    /// Active users.
    pub fn active() -> laravel::db::Builder<Self> {
        Self::query().filter(Self::status.eq(true))
    }
}

/// Session guard provider for [`User`] that only finds active users. Register it in `with_auth`:
/// `auth.session::<ActiveUsers>()`. Deactivating a user logs them out on their next request.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActiveUsers;

impl UserProvider for ActiveUsers {
    type User = User;

    async fn find(&self, id: &i64) -> laravel::Result<Option<User>> {
        User::active().filter(User::id.eq(*id)).first().await
    }

    async fn find_for_login(&self, login: &str) -> laravel::Result<Option<User>> {
        User::active().filter(User::email.eq(login)).first().await
    }

    async fn update_password(&self, user: &User, password: &PasswordHash) -> laravel::Result<()> {
        let mut user = user.clone();
        update!(user {
            password: password.clone(),
        })
        .await?;
        Ok(())
    }

    async fn update_remember_token(&self, user: &User, token: &str) -> laravel::Result<()> {
        User::query()
            .filter(User::id.eq(user.auth_id()))
            .update()
            .remember_token(Some(RememberToken(token.to_owned())))
            .await?;
        Ok(())
    }

    async fn mark_email_as_verified(&self, user: &User) -> laravel::Result<()> {
        user.clone().mark_email_as_verified().await
    }
}

async fn forget_count_on_create(_: Event<Created<User>>) -> laravel::Result<()> {
    laravel::cache::forget(USERS_COUNT_CACHE_KEY).await?;
    Ok(())
}

async fn forget_count_on_delete(_: Event<Deleted<User>>) -> laravel::Result<()> {
    laravel::cache::forget(USERS_COUNT_CACHE_KEY).await?;
    Ok(())
}

/// Registers the `users` migration, the count-cache listeners and [`ActiveUsers`].
pub struct UserServiceProvider;

impl ServiceProvider for UserServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.events().listen(forget_count_on_create);
        app.events().listen(forget_count_on_delete);
        app.instance(ActiveUsers);
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");
