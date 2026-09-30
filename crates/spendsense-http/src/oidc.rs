use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use reqwest::{Client, Url};
use serde::Deserialize;
use std::{sync::Arc, time::Duration};
use tokio::sync::RwLock;

#[derive(Debug)]
pub enum OidcError {
    InvalidToken,
    ProviderUnavailable,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProviderProfile {
    pub sub: String,
    pub email: Option<String>,
}

#[derive(Deserialize)]
struct Discovery {
    issuer: String,
    jwks_uri: String,
    userinfo_endpoint: String,
}

#[derive(Clone, Deserialize)]
struct Jwk {
    kid: String,
    kty: String,
    #[serde(rename = "use")]
    key_use: Option<String>,
    alg: Option<String>,
    n: String,
    e: String,
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
    iss: String,
    aud: serde_json::Value,
}

pub struct Oidc {
    issuer: String,
    audience: String,
    jwks_uri: Url,
    userinfo_endpoint: Url,
    client: Client,
    keys: Arc<RwLock<Vec<Jwk>>>,
}

impl Oidc {
    pub async fn discover(issuer: &str, audience: &str) -> Result<Self, OidcError> {
        let issuer_url = Url::parse(issuer).map_err(|_| OidcError::ProviderUnavailable)?;
        if issuer_url.scheme() != "https"
            || issuer_url.query().is_some()
            || issuer_url.fragment().is_some()
        {
            return Err(OidcError::ProviderUnavailable);
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| OidcError::ProviderUnavailable)?;
        let discovery_url = issuer_url
            .join(".well-known/openid-configuration")
            .map_err(|_| OidcError::ProviderUnavailable)?;
        let metadata: Discovery = client
            .get(discovery_url)
            .send()
            .await
            .map_err(|_| OidcError::ProviderUnavailable)?
            .error_for_status()
            .map_err(|_| OidcError::ProviderUnavailable)?
            .json()
            .await
            .map_err(|_| OidcError::ProviderUnavailable)?;
        let jwks_uri =
            Url::parse(&metadata.jwks_uri).map_err(|_| OidcError::ProviderUnavailable)?;
        let userinfo_endpoint =
            Url::parse(&metadata.userinfo_endpoint).map_err(|_| OidcError::ProviderUnavailable)?;
        if metadata.issuer != issuer
            || !same_origin(&issuer_url, &jwks_uri)
            || !same_origin(&issuer_url, &userinfo_endpoint)
        {
            return Err(OidcError::ProviderUnavailable);
        }
        let keys = fetch_keys(&client, &jwks_uri).await?;
        Ok(Self {
            issuer: issuer.into(),
            audience: audience.into(),
            jwks_uri,
            userinfo_endpoint,
            client,
            keys: Arc::new(RwLock::new(keys)),
        })
    }

    pub async fn validate(&self, token: &str) -> Result<String, OidcError> {
        let header = decode_header(token).map_err(|_| OidcError::InvalidToken)?;
        if header.alg != Algorithm::RS256 {
            return Err(OidcError::InvalidToken);
        }
        let kid = header.kid.ok_or(OidcError::InvalidToken)?;
        let mut key = self
            .keys
            .read()
            .await
            .iter()
            .find(|key| usable(key, &kid))
            .cloned();
        if key.is_none() {
            let refreshed = fetch_keys(&self.client, &self.jwks_uri).await?;
            key = refreshed.iter().find(|key| usable(key, &kid)).cloned();
            *self.keys.write().await = refreshed;
        }
        let key = key.ok_or(OidcError::InvalidToken)?;
        let decoding_key = DecodingKey::from_rsa_components(&key.n, &key.e)
            .map_err(|_| OidcError::InvalidToken)?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.leeway = 0;
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let claims = decode::<Claims>(token, &decoding_key, &validation)
            .map_err(|_| OidcError::InvalidToken)?
            .claims;
        if claims.sub.is_empty() || claims.sub.len() > 255 {
            return Err(OidcError::InvalidToken);
        }
        let _ = (claims.exp, claims.iss, claims.aud);
        Ok(claims.sub)
    }

    pub async fn user_info(
        &self,
        token: &str,
        expected_sub: &str,
    ) -> Result<ProviderProfile, OidcError> {
        let profile: ProviderProfile = self
            .client
            .get(self.userinfo_endpoint.clone())
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| OidcError::ProviderUnavailable)?
            .error_for_status()
            .map_err(|_| OidcError::ProviderUnavailable)?
            .json()
            .await
            .map_err(|_| OidcError::ProviderUnavailable)?;
        verify_profile(profile, expected_sub)
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }
}

#[cfg(test)]
pub(crate) fn test_stub() -> Oidc {
    Oidc {
        issuer: "https://issuer.example/".into(),
        audience: "https://api.example".into(),
        jwks_uri: Url::parse("https://issuer.example/keys").unwrap(),
        userinfo_endpoint: Url::parse("https://issuer.example/userinfo").unwrap(),
        client: Client::new(),
        keys: Arc::new(RwLock::new(vec![])),
    }
}

fn verify_profile(
    profile: ProviderProfile,
    expected_sub: &str,
) -> Result<ProviderProfile, OidcError> {
    if profile.sub != expected_sub {
        return Err(OidcError::InvalidToken);
    }
    Ok(profile)
}

fn same_origin(issuer: &Url, endpoint: &Url) -> bool {
    endpoint.scheme() == "https"
        && endpoint.host_str() == issuer.host_str()
        && endpoint.port_or_known_default() == issuer.port_or_known_default()
        && endpoint.username().is_empty()
        && endpoint.password().is_none()
}

fn usable(key: &Jwk, kid: &str) -> bool {
    key.kid == kid
        && key.kty == "RSA"
        && key.key_use.as_deref().is_none_or(|usage| usage == "sig")
        && key.alg.as_deref().is_none_or(|alg| alg == "RS256")
}

async fn fetch_keys(client: &Client, url: &Url) -> Result<Vec<Jwk>, OidcError> {
    let keys: Jwks = client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| OidcError::ProviderUnavailable)?
        .error_for_status()
        .map_err(|_| OidcError::ProviderUnavailable)?
        .json()
        .await
        .map_err(|_| OidcError::ProviderUnavailable)?;
    if keys.keys.is_empty() {
        return Err(OidcError::ProviderUnavailable);
    }
    Ok(keys.keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use jsonwebtoken::{EncodingKey, Header, encode};
    use rsa::{RsaPrivateKey, pkcs8::EncodePrivateKey, traits::PublicKeyParts};
    use serde_json::json;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[tokio::test]
    async fn validates_signature_issuer_audience_and_expiration() {
        let private = RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048).unwrap();
        let pem = private.to_pkcs8_pem(rsa::pkcs8::LineEnding::LF).unwrap();
        let jwk = Jwk {
            kid: "test-key".into(),
            kty: "RSA".into(),
            key_use: Some("sig".into()),
            alg: Some("RS256".into()),
            n: URL_SAFE_NO_PAD.encode(private.n().to_bytes_be()),
            e: URL_SAFE_NO_PAD.encode(private.e().to_bytes_be()),
        };
        let oidc = Oidc {
            issuer: "https://issuer.example/".into(),
            audience: "https://api.example".into(),
            jwks_uri: Url::parse("https://issuer.example/keys").unwrap(),
            userinfo_endpoint: Url::parse("https://issuer.example/userinfo").unwrap(),
            client: Client::new(),
            keys: Arc::new(RwLock::new(vec![jwk])),
        };
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some("test-key".into());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let sign = |issuer: &str, audience: &str, exp: u64| {
            encode(
                &header,
                &json!({"iss": issuer, "aud": audience, "sub": "subject-1", "exp": exp}),
                &EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap(),
            )
            .unwrap()
        };
        assert_eq!(
            oidc.validate(&sign(
                "https://issuer.example/",
                "https://api.example",
                now + 60
            ))
            .await
            .unwrap(),
            "subject-1"
        );
        assert!(matches!(
            oidc.validate(&sign(
                "https://other.example/",
                "https://api.example",
                now + 60
            ))
            .await,
            Err(OidcError::InvalidToken)
        ));
        assert!(matches!(
            oidc.validate(&sign(
                "https://issuer.example/",
                "https://other.example",
                now + 60
            ))
            .await,
            Err(OidcError::InvalidToken)
        ));
        assert!(matches!(
            oidc.validate(&sign(
                "https://issuer.example/",
                "https://api.example",
                now - 1
            ))
            .await,
            Err(OidcError::InvalidToken)
        ));
        let tampered = sign("https://issuer.example/", "https://api.example", now + 60)
            .replace("subject-1", "subject-2");
        // Replacing the signature itself reliably invalidates the JWT.
        let mut pieces: Vec<_> = tampered.split('.').map(str::to_owned).collect();
        let replacement = if pieces[2].starts_with('A') { "B" } else { "A" };
        pieces[2].replace_range(0..1, replacement);
        assert!(matches!(
            oidc.validate(&pieces.join(".")).await,
            Err(OidcError::InvalidToken)
        ));
    }

    #[test]
    fn rejects_mismatched_userinfo_subject() {
        let profile = ProviderProfile {
            sub: "another-user".into(),
            email: None,
        };
        assert!(matches!(
            verify_profile(profile, "expected-user"),
            Err(OidcError::InvalidToken)
        ));
    }
}
