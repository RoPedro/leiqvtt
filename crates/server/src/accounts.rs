//! Accounts, passwords and sessions (protocol `auth` module).
//!
//! Passwords are hashed with Argon2id (on a blocking thread: it is slow on purpose).
//! Session tokens and invite tokens are 32 random bytes; only their SHA-256 is stored, so
//! a copy of the database doesn't let anyone sign in.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use leiqvtt_protocol::{
    DISPLAY_NAME_MAX, GameChoice, LoginRequest, LoginResponse, PASSWORD_MAX, PASSWORD_MIN, Player,
    Session, USERNAME_MAX, USERNAME_MIN, UpdateProfileRequest, User, UserRole,
};
use rand::RngExt;
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};

/// How long a sign-in lasts.
const SESSION_DAYS: &str = "+30 days";

/// Why an account request was refused. Each maps to a stable API error code.
#[derive(Debug, thiserror::Error)]
pub enum AccountError {
    #[error("wrong username or password")]
    InvalidCredentials,
    #[error("usernames have {USERNAME_MIN} to {USERNAME_MAX} letters, digits, '.', '_' or '-'")]
    UsernameInvalid,
    #[error("that username is taken in this game")]
    UsernameTaken,
    #[error("display names have 1 to {DISPLAY_NAME_MAX} characters")]
    DisplayNameInvalid,
    #[error("passwords have at least {PASSWORD_MIN} characters")]
    PasswordTooShort,
    #[error("passwords have at most {PASSWORD_MAX} characters")]
    PasswordTooLong,
    #[error("the current password is wrong")]
    CurrentPasswordWrong,
    #[error("password hashing failed: {0}")]
    Hash(String),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl AccountError {
    pub fn code(&self) -> &'static str {
        match self {
            AccountError::InvalidCredentials => "invalid_credentials",
            AccountError::UsernameInvalid => "username_invalid",
            AccountError::UsernameTaken => "username_taken",
            AccountError::DisplayNameInvalid => "display_name_invalid",
            AccountError::PasswordTooShort => "password_too_short",
            AccountError::PasswordTooLong => "password_too_long",
            AccountError::CurrentPasswordWrong => "current_password_wrong",
            AccountError::Hash(_) | AccountError::Database(_) => "internal",
        }
    }
}

// ── Validation ────────────────────────────────────────────────────────────

pub fn valid_username(username: &str) -> Result<String, AccountError> {
    let username = username.trim();
    let ok = (USERNAME_MIN..=USERNAME_MAX).contains(&username.chars().count())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok {
        Ok(username.to_owned())
    } else {
        Err(AccountError::UsernameInvalid)
    }
}

pub fn valid_display_name(name: &str) -> Result<String, AccountError> {
    let name = name.trim();
    let count = name.chars().count();
    if count == 0 || count > DISPLAY_NAME_MAX || name.chars().any(char::is_control) {
        return Err(AccountError::DisplayNameInvalid);
    }
    Ok(name.to_owned())
}

pub fn valid_password(password: &str) -> Result<(), AccountError> {
    match password.chars().count() {
        n if n < PASSWORD_MIN => Err(AccountError::PasswordTooShort),
        n if n > PASSWORD_MAX => Err(AccountError::PasswordTooLong),
        _ => Ok(()),
    }
}

// ── Secrets ───────────────────────────────────────────────────────────────

pub async fn hash_password(password: String) -> Result<String, AccountError> {
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::PasswordHasher;
        argon2::Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| AccountError::Hash(e.to_string()))
    })
    .await
    .map_err(|e| AccountError::Hash(e.to_string()))?
}

pub async fn verify_password(password: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::PasswordVerifier;
        use argon2::password_hash::phc::PasswordHash;
        PasswordHash::new(&hash).is_ok_and(|parsed| {
            argon2::Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
    })
    .await
    .unwrap_or(false)
}

/// A new random token (43 URL-safe characters).
pub fn new_token() -> String {
    let bytes: [u8; 32] = rand::rng().random();
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What the database stores for a token.
pub fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ── Users ─────────────────────────────────────────────────────────────────

fn user_from_row(row: &SqliteRow) -> Result<User, sqlx::Error> {
    let role: String = row.try_get("role")?;
    Ok(User {
        id: row.try_get("id")?,
        username: row.try_get("username")?,
        display_name: row.try_get("display_name")?,
        role: if role == "admin" {
            UserRole::Admin
        } else {
            UserRole::Player
        },
        campaign_id: row.try_get("campaign_id")?,
    })
}

/// Inserts an account. `username` and `display_name` must already be valid.
pub async fn insert_user(
    conn: &mut SqliteConnection,
    campaign_id: Option<&str>,
    username: &str,
    display_name: &str,
    password_hash: &str,
) -> Result<User, AccountError> {
    let id = uuid::Uuid::now_v7().to_string();
    let role = if campaign_id.is_none() {
        "admin"
    } else {
        "player"
    };
    let result = sqlx::query(
        "INSERT INTO users (id, campaign_id, role, username, username_key, display_name,
                            password_hash, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(role)
    .bind(username)
    .bind(username.to_lowercase())
    .bind(display_name)
    .bind(password_hash)
    .execute(&mut *conn)
    .await;
    match result {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(AccountError::UsernameTaken);
        }
        other => {
            other?;
        }
    }
    Ok(User {
        id,
        username: username.to_owned(),
        display_name: display_name.to_owned(),
        role: if campaign_id.is_none() {
            UserRole::Admin
        } else {
            UserRole::Player
        },
        campaign_id: campaign_id.map(str::to_owned),
    })
}

/// Creates the admin from `LEIQVTT_ADMIN_USERNAME` / `LEIQVTT_ADMIN_PASSWORD` if there is
/// no admin yet. Returns whether one was created; an existing admin is never changed.
pub async fn ensure_admin(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<bool, AccountError> {
    if admin_exists(pool).await? {
        return Ok(false);
    }
    let username = valid_username(username)?;
    valid_password(password)?;
    let hash = hash_password(password.to_owned()).await?;
    let mut conn = pool.acquire().await?;
    insert_user(&mut conn, None, &username, &username, &hash).await?;
    Ok(true)
}

/// Whether an admin account exists.
pub async fn admin_exists(pool: &SqlitePool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE role = 'admin')")
        .fetch_one(pool)
        .await
}

// ── Sessions ──────────────────────────────────────────────────────────────

pub async fn create_session(
    conn: &mut SqliteConnection,
    user: User,
) -> Result<Session, AccountError> {
    let token = new_token();
    let expires_at: String = sqlx::query_scalar(
        "INSERT INTO sessions (token_hash, user_id, created_at, expires_at)
         VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?))
         RETURNING expires_at",
    )
    .bind(token_hash(&token))
    .bind(&user.id)
    .bind(SESSION_DAYS)
    .fetch_one(&mut *conn)
    .await?;
    Ok(Session {
        token,
        user,
        expires_at,
    })
}

/// The signed-in user for a bearer token, if the session exists and hasn't expired.
pub async fn user_for_token(pool: &SqlitePool, token: &str) -> Result<Option<User>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT u.id, u.username, u.display_name, u.role, u.campaign_id
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(token_hash(token))
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(user_from_row).transpose()
}

pub async fn logout(pool: &SqlitePool, token: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(token_hash(token))
        .execute(pool)
        .await?;
    // Housekeeping: drop expired sessions while we're here.
    sqlx::query("DELETE FROM sessions WHERE expires_at <= strftime('%Y-%m-%dT%H:%M:%fZ', 'now')")
        .execute(pool)
        .await?;
    Ok(())
}

/// Signs in. The admin wins when the same credentials also open player accounts, unless
/// `campaign_id` picks a game. Several matching player accounts → [`LoginResponse::ChooseGame`].
pub async fn login(
    pool: &SqlitePool,
    request: LoginRequest,
) -> Result<LoginResponse, AccountError> {
    let key = request.username.trim().to_lowercase();
    let rows = sqlx::query(
        "SELECT u.id, u.username, u.display_name, u.role, u.campaign_id, u.password_hash,
                c.name AS campaign_name
         FROM users u LEFT JOIN campaigns c ON c.id = u.campaign_id
         WHERE u.username_key = ?
         ORDER BY u.role = 'admin' DESC, c.name",
    )
    .bind(&key)
    .fetch_all(pool)
    .await?;

    let mut matches = Vec::new();
    for row in &rows {
        let user = user_from_row(row)?;
        if let Some(wanted) = request.campaign_id.as_deref()
            && user.campaign_id.as_deref() != Some(wanted)
        {
            continue;
        }
        let hash: String = row.try_get("password_hash")?;
        if verify_password(request.password.clone(), hash).await {
            let campaign_name: Option<String> = row.try_get("campaign_name")?;
            matches.push((user, campaign_name));
        }
    }

    let chosen = match matches.len() {
        0 => return Err(AccountError::InvalidCredentials),
        _ if matches[0].0.role == UserRole::Admin || matches.len() == 1 => matches.swap_remove(0).0,
        _ => {
            return Ok(LoginResponse::ChooseGame {
                games: matches
                    .into_iter()
                    .filter_map(|(user, name)| {
                        Some(GameChoice {
                            campaign_id: user.campaign_id?,
                            campaign_name: name.unwrap_or_default(),
                        })
                    })
                    .collect(),
            });
        }
    };
    let mut conn = pool.acquire().await?;
    Ok(LoginResponse::SignedIn(
        create_session(&mut conn, chosen).await?,
    ))
}

// ── Profile ───────────────────────────────────────────────────────────────

/// The players of a game, by name.
pub async fn players(pool: &SqlitePool, campaign_id: &str) -> Result<Vec<Player>, sqlx::Error> {
    sqlx::query(
        "SELECT id, display_name FROM users WHERE campaign_id = ? AND role = 'player'
         ORDER BY display_name COLLATE NOCASE, id",
    )
    .bind(campaign_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|row| {
        Ok(Player {
            id: row.try_get("id")?,
            display_name: row.try_get("display_name")?,
        })
    })
    .collect()
}

pub async fn get_user(pool: &SqlitePool, id: &str) -> Result<User, AccountError> {
    let row =
        sqlx::query("SELECT id, username, display_name, role, campaign_id FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?
            .ok_or(AccountError::InvalidCredentials)?;
    Ok(user_from_row(&row)?)
}

pub async fn update_profile(
    pool: &SqlitePool,
    user_id: &str,
    request: UpdateProfileRequest,
) -> Result<User, AccountError> {
    let display_name = request
        .display_name
        .as_deref()
        .map(valid_display_name)
        .transpose()?;
    let new_hash = match request.new_password {
        Some(new_password) => {
            valid_password(&new_password)?;
            let current: String =
                sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
                    .bind(user_id)
                    .fetch_one(pool)
                    .await?;
            let given = request.current_password.unwrap_or_default();
            if !verify_password(given, current).await {
                return Err(AccountError::CurrentPasswordWrong);
            }
            Some(hash_password(new_password).await?)
        }
        None => None,
    };
    sqlx::query(
        "UPDATE users SET display_name = coalesce(?, display_name),
                          password_hash = coalesce(?, password_hash)
         WHERE id = ?",
    )
    .bind(display_name)
    .bind(new_hash)
    .bind(user_id)
    .execute(pool)
    .await?;
    get_user(pool, user_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames() {
        assert_eq!(valid_username("  Jane_Doe ").unwrap(), "Jane_Doe");
        assert!(valid_username("jd").is_err());
        assert!(valid_username("jane doe").is_err());
        assert!(valid_username("joão").is_err());
    }

    #[test]
    fn tokens_are_random_and_hashed() {
        let (a, b) = (new_token(), new_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert_eq!(token_hash(&a).len(), 64);
        assert_eq!(token_hash(&a), token_hash(&a));
    }

    #[tokio::test]
    async fn passwords_round_trip() {
        let hash = hash_password("correct horse".into()).await.unwrap();
        assert!(verify_password("correct horse".into(), hash.clone()).await);
        assert!(!verify_password("wrong horse".into(), hash).await);
    }
}
