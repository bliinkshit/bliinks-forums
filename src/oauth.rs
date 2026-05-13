// src/oauth.rs
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Client;
use serde::Deserialize;

use crate::{cfg::CONFIG, error::AppError};

const NONCE_LEN: usize = 12;

fn cipher() -> Result<Aes256Gcm, AppError> {
    let raw = hex::decode(&CONFIG.oauth.token_encryption_key)
        .map_err(|_| AppError::Internal("invalid token_encryption_key: expected 64 hex chars".into()))?;
    if raw.len() != 32 {
        return Err(AppError::Internal("token_encryption_key must be 32 bytes (64 hex chars)".into()));
    }
    Ok(Aes256Gcm::new_from_slice(&raw).map_err(|e| AppError::Internal(e.to_string()))?)
}

pub fn encrypt_token(plaintext: &str) -> Result<String, AppError> {
    use aes_gcm::aead::OsRng;
    use aes_gcm::aead::rand_core::RngCore;

    let cipher = cipher()?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let mut combined = nonce_bytes.to_vec();
    combined.extend_from_slice(&ciphertext);
    Ok(URL_SAFE_NO_PAD.encode(combined))
}

pub fn decrypt_token(encoded: &str) -> Result<String, AppError> {
    let combined = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| AppError::Internal("token decode failed".into()))?;

    if combined.len() < NONCE_LEN {
        return Err(AppError::Internal("token too short".into()));
    }

    let (nonce_bytes, ciphertext) = combined.split_at(NONCE_LEN);
    let nonce  = Nonce::from_slice(nonce_bytes);
    let cipher = cipher()?;

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| AppError::OAuth("token decryption failed".into()))?;

    String::from_utf8(plaintext).map_err(|e| AppError::Internal(e.to_string()))
}

pub fn authorize_url(state: &str) -> String {
    let enc = |s: &str| urlencoding::encode(s).into_owned();
    let params = format!(
        "client_id={}&redirect_uri={}&response_type=code&scope={}&state={}",
        enc(&CONFIG.oauth.client_id),
        enc(&CONFIG.oauth.redirect_uri),
        enc("openid profile"),
        enc(state),
    );
    format!("{}/oauth/authorize?{}", CONFIG.oauth.base_url.trim_end_matches('/'), params)
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token:  String,
    pub refresh_token: String,
    pub expires_in:    i64,
}

#[derive(Debug, Deserialize)]
pub struct UserInfo {
    pub sub:          String,
    pub username:     String,
    pub date_created: String,
    pub display_name: Option<String>,
    pub color:        Option<String>,
    pub picture:      Option<String>,
}

pub async fn exchange_code(
    client: &Client,
    code:   &str,
) -> Result<TokenResponse, AppError> {
    let base = CONFIG.oauth.base_url.trim_end_matches('/');
    let res = client
        .post(format!("{base}/oauth/token"))
        .form(&[
            ("grant_type",    "authorization_code"),
            ("code",          code),
            ("redirect_uri",  &CONFIG.oauth.redirect_uri),
            ("client_id",     &CONFIG.oauth.client_id),
            ("client_secret", &CONFIG.oauth.client_secret),
        ])
        .send()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))?;

    if !res.status().is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(AppError::OAuth(format!("token exchange failed: {body}")));
    }

    res.json::<TokenResponse>()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))
}

pub async fn refresh_tokens(
    client:        &Client,
    refresh_token: &str,
) -> Result<TokenResponse, AppError> {
    let base = CONFIG.oauth.base_url.trim_end_matches('/');
    let res = client
        .post(format!("{base}/oauth/token"))
        .form(&[
            ("grant_type",    "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id",     &CONFIG.oauth.client_id),
            ("client_secret", &CONFIG.oauth.client_secret),
        ])
        .send()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))?;

    if !res.status().is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(AppError::OAuth(format!("token refresh failed: {body}")));
    }

    res.json::<TokenResponse>()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))
}

pub async fn fetch_userinfo(
    client:       &Client,
    access_token: &str,
) -> Result<UserInfo, AppError> {
    let base = CONFIG.oauth.base_url.trim_end_matches('/');
    let res = client
        .get(format!("{base}/oauth/userinfo"))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))?;

    if !res.status().is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(AppError::OAuth(format!("userinfo fetch failed: {body}")));
    }

    res.json::<UserInfo>()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))
}

pub async fn revoke_token(
    client: &Client,
    token:  &str,
) -> Result<(), AppError> {
    let base = CONFIG.oauth.base_url.trim_end_matches('/');
    client
        .post(format!("{base}/oauth/token/revoke"))
        .form(&[
            ("token",         token),
            ("client_id",     &CONFIG.oauth.client_id),
            ("client_secret", &CONFIG.oauth.client_secret),
        ])
        .send()
        .await
        .map_err(|e| AppError::OAuth(e.to_string()))?;
    Ok(())
}
