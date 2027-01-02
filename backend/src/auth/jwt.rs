use chrono::Utc;
use ed25519_dalek::{
    SigningKey,
    pkcs8::{EncodePrivateKey, EncodePublicKey},
};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::rngs::OsRng;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::roles::UserRole;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessTokenClaims {
    pub sub: Uuid,
    pub role: UserRole,
    pub ver: i32,
    pub jti: Uuid,
    pub iat: usize,
    pub exp: usize,
}

/// Asymmetric EdDSA (Ed25519) JWT issuer and verifier.
pub struct JwtService {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    access_ttl_secs: i64,
}

impl JwtService {
    pub fn from_pem(
        private_pem: &SecretString,
        public_pem: &str,
        access_ttl_secs: i64,
    ) -> Result<Self, AppError> {
        let encoding_key = EncodingKey::from_ed_pem(private_pem.expose_secret().as_bytes())
            .map_err(|e| AppError::Internal(format!("Invalid Ed25519 private key PEM: {e}")))?;
        let decoding_key = DecodingKey::from_ed_pem(public_pem.as_bytes())
            .map_err(|e| AppError::Internal(format!("Invalid Ed25519 public key PEM: {e}")))?;
        Ok(Self {
            encoding_key,
            decoding_key,
            access_ttl_secs,
        })
    }

    /// Generates a fresh Ed25519 PKCS#8 PEM keypair `(private_pem, public_pem)` for deployment or tests.
    pub fn generate_keypair_pem() -> Result<(String, String), AppError> {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self::encode_signing_key(&signing_key)
    }

    /// Deterministically derives an Ed25519 PKCS#8 PEM keypair from a high-entropy secret seed
    /// (used on PaaS environments such as Render where `generateValue: true` supplies a persistent secret).
    pub fn keypair_pem_from_seed(seed: &SecretString) -> Result<(String, String), AppError> {
        use sha2::{Digest, Sha256};

        let raw = seed.expose_secret().trim();
        if raw.len() < 16 {
            return Err(AppError::Internal(
                "JWT_SEED_SECRET must be at least 16 characters".to_string(),
            ));
        }
        let digest = Sha256::digest(raw.as_bytes());
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(&digest);
        let signing_key = SigningKey::from_bytes(&bytes);
        Self::encode_signing_key(&signing_key)
    }

    fn encode_signing_key(signing_key: &SigningKey) -> Result<(String, String), AppError> {
        let private_pem = signing_key
            .to_pkcs8_pem(Default::default())
            .map_err(|e| AppError::Internal(format!("Failed encoding Ed25519 private PEM: {e}")))?
            .to_string();
        let public_pem = signing_key
            .verifying_key()
            .to_public_key_pem(Default::default())
            .map_err(|e| AppError::Internal(format!("Failed encoding Ed25519 public PEM: {e}")))?;
        Ok((private_pem, public_pem))
    }

    pub fn access_ttl_secs(&self) -> i64 {
        self.access_ttl_secs
    }

    pub fn issue_access_token(
        &self,
        user_id: Uuid,
        role: UserRole,
        token_version: i32,
    ) -> Result<String, AppError> {
        let now = Utc::now().timestamp();
        let exp = now + self.access_ttl_secs;
        let claims = AccessTokenClaims {
            sub: user_id,
            role,
            ver: token_version,
            jti: Uuid::now_v7(),
            iat: usize::try_from(now).unwrap_or(0),
            exp: usize::try_from(exp).unwrap_or(0),
        };
        let header = Header::new(Algorithm::EdDSA);
        encode(&header, &claims, &self.encoding_key)
            .map_err(|e| AppError::Internal(format!("JWT signing error: {e}")))
    }

    pub fn verify_access_token(&self, token: &str) -> Result<AccessTokenClaims, AppError> {
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.leeway = 5;
        validation.validate_exp = true;

        match decode::<AccessTokenClaims>(token, &self.decoding_key, &validation) {
            Ok(data) => Ok(data.claims),
            Err(err) => {
                if matches!(err.kind(), jsonwebtoken::errors::ErrorKind::ExpiredSignature) {
                    Err(AppError::Unauthorized {
                        code: "TOKEN_EXPIRED",
                        message: "انتهت صلاحية الجلسة، يرجى تجديد الدخول".to_string(),
                    })
                } else {
                    Err(AppError::Unauthorized {
                        code: "INVALID_TOKEN",
                        message: "رمز المصادقة غير صالح".to_string(),
                    })
                }
            }
        }
    }
}
