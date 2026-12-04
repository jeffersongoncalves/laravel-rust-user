use laravel::auth::{Authenticatable, UserProvider};
use laravel::config::Env;
use laravel::testing::prelude::*;
use laravel_rust_user::{ActiveUsers, USERS_COUNT_CACHE_KEY, User, UserServiceProvider};

fn app(db: &str) -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("SESSION_DRIVER", "memory"),
            ("CACHE_STORE", "memory"),
            ("DB_CONNECTION", "primary"),
            (
                "DATABASE_URL",
                &format!("sqlite://target/user-{db}.sqlite?mode=rwc"),
            ),
        ]))
        .with_providers(|providers| {
            providers.add(UserServiceProvider);
        })
        .with_auth(|auth, _| {
            auth.session::<ActiveUsers>();
        })
        .with_routing(|route, _| {
            route.web(|route| {
                route.get(
                    "/me",
                    async |auth: laravel::auth::Auth<User>| -> laravel::Result<String> {
                        Ok(auth
                            .user()
                            .await?
                            .map_or_else(|| "guest".to_owned(), |u| u.name))
                    },
                );
            });
        })
        .refresh_database()
        .create()
}

#[tokio::test]
async fn users_register_log_in_and_get_locked_out() -> laravel::Result<()> {
    app("login")
        .scope(async || {
            let mut ada = User::register("Ada", "ada@acme.com", "secret-pass").await?;
            assert!(ada.is_active());
            assert!(!ada.has_verified_email());
            assert!(laravel::hash::check("secret-pass", &ada.password).await);

            let users = ActiveUsers;
            assert!(users.find_for_login("ada@acme.com").await?.is_some());
            users.update_remember_token(&ada, "token-1").await?;
            let found = users.find(&ada.id).await?.unwrap();
            assert_eq!(found.remember_token(), Some("token-1"));

            ada.deactivate().await?;
            assert!(users.find_for_login("ada@acme.com").await?.is_none());
            assert!(users.find(&ada.id).await?.is_none(), "logged out");
            ada.activate().await?;

            users.mark_email_as_verified(&ada).await?;
            assert!(
                User::find_by_email("ada@acme.com")
                    .await?
                    .unwrap()
                    .has_verified_email()
            );

            ada.change_password("new-pass-123").await?;
            assert!(laravel::hash::check("new-pass-123", &ada.password).await);
            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_cached_count_refreshes_on_create_and_delete() -> laravel::Result<()> {
    app("count")
        .scope(async || {
            User::register("Ada", "ada@acme.com", "secret-pass").await?;
            assert_eq!(User::cached_count().await?, 1);
            assert!(laravel::cache::has(USERS_COUNT_CACHE_KEY).await?);

            let bob = User::register("Bob", "bob@acme.com", "secret-pass").await?;
            assert_eq!(User::cached_count().await?, 2);
            bob.delete().await?;
            assert_eq!(User::cached_count().await?, 1);
            assert_eq!(User::active().count().await?, 1);
            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_session_guard_serves_the_user() -> laravel::Result<()> {
    let app = app("guard");
    app.scope(async || {
        let ada = User::register("Ada", "ada@acme.com", "secret-pass").await?;
        app.get("/me").await.assert_ok().assert_see("guest");
        app.get("/me")
            .acting_as(&ada)
            .await
            .assert_ok()
            .assert_see("Ada");
        Ok(())
    })
    .await
}
