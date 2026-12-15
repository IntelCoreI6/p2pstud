// src-tauri/src/p2p/anchor_voucher.rs
// Anchor Attestation Vouchers: Cryptographically signed uptime & seeding vouchers issued by anchor nodes.

use anyhow::{bail, Context, Result};
use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

/// Maximum allowed voucher lifetime (30 days) — AUDIT-21.
pub const MAX_VOUCHER_TTL_SECS: u64 = 30 * 86_400;
/// Maximum allowed future clock skew on `issued_at` (5 minutes) — AUDIT-21.
pub const MAX_VOUCHER_FUTURE_SKEW_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnchorVoucher {
    pub anchor_node_id: String,
    pub subject_node_id: String,
    #[serde(default)]
    pub network_id: String,
    pub voucher_type: String,
    pub bytes_served: u64,
    pub issued_at: u64,
    pub expires_at: u64,
    pub signature: String,
}

impl AnchorVoucher {
    /// Canonical signing payload for an attestation voucher, domain-separated by `network_id` (AUDIT-21).
    pub fn payload_string(
        network_id: &str,
        anchor_node_id: &str,
        subject_node_id: &str,
        voucher_type: &str,
        bytes_served: u64,
        issued_at: u64,
        expires_at: u64,
    ) -> String {
        format!(
            "voucher:{network_id}:{anchor_node_id}:{subject_node_id}:{voucher_type}:{bytes_served}:{issued_at}:{expires_at}"
        )
    }

    /// Validate that variable string fields contain no `:` delimiter or control characters (AUDIT-60).
    fn validate_field(name: &str, value: &str) -> Result<()> {
        if value.is_empty() || value.len() > 256 {
            bail!("Voucher field '{name}' has invalid length");
        }
        if value.contains(':') || value.bytes().any(|b| b < 0x20 || b == 0x7f) {
            bail!("Voucher field '{name}' contains forbidden delimiter or control character");
        }
        Ok(())
    }

    /// Issue and sign a new attestation voucher with the anchor's private Ed25519 key.
    pub fn issue(
        anchor_key: &SecretKey,
        network_id: &str,
        subject_node_id: &str,
        voucher_type: &str,
        bytes_served: u64,
        ttl_secs: u64,
    ) -> Result<Self> {
        if ttl_secs == 0 || ttl_secs > MAX_VOUCHER_TTL_SECS {
            bail!("Voucher TTL must be between 1 and {MAX_VOUCHER_TTL_SECS} seconds");
        }
        let anchor_node_id = anchor_key.public().to_string();
        Self::validate_field("network_id", network_id)?;
        Self::validate_field("anchor_node_id", &anchor_node_id)?;
        Self::validate_field("subject_node_id", subject_node_id)?;
        Self::validate_field("voucher_type", voucher_type)?;
        if crate::storage::db::is_matching_node_id(&anchor_node_id, subject_node_id) {
            bail!("Anchor cannot issue a voucher to itself");
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let expires_at = now.saturating_add(ttl_secs);

        let payload = Self::payload_string(
            network_id,
            &anchor_node_id,
            subject_node_id,
            voucher_type,
            bytes_served,
            now,
            expires_at,
        );

        let signature = anchor_key.sign(payload.as_bytes());
        let sig_bytes = signature.to_bytes();
        let signature_hex: String = sig_bytes.iter().map(|b| format!("{b:02x}")).collect();

        Ok(Self {
            anchor_node_id,
            subject_node_id: subject_node_id.to_string(),
            network_id: network_id.to_string(),
            voucher_type: voucher_type.to_string(),
            bytes_served,
            issued_at: now,
            expires_at,
            signature: signature_hex,
        })
    }

    /// Verify trusted anchor allowlist, network binding, non-self issuance, TTL/timestamp bounds,
    /// and Ed25519 signature of this voucher (AUDIT-21, AUDIT-60).
    pub fn verify(&self, trusted_anchors: &[String], expected_network_id: &str) -> Result<bool> {
        Self::validate_field("network_id", &self.network_id)?;
        Self::validate_field("anchor_node_id", &self.anchor_node_id)?;
        Self::validate_field("subject_node_id", &self.subject_node_id)?;
        Self::validate_field("voucher_type", &self.voucher_type)?;

        if !trusted_anchors
            .iter()
            .any(|a| crate::storage::db::is_matching_node_id(a, &self.anchor_node_id))
        {
            bail!("Anchor node '{}' is not in the trusted anchor allowlist", self.anchor_node_id);
        }

        if crate::storage::db::is_matching_node_id(&self.anchor_node_id, &self.subject_node_id) {
            bail!("Self-issued anchor voucher rejected");
        }

        if self.network_id != expected_network_id {
            bail!("Anchor voucher network_id mismatch (cross-network replay rejected)");
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        if self.issued_at > now.saturating_add(MAX_VOUCHER_FUTURE_SKEW_SECS) {
            bail!("Anchor voucher issued_at is too far in the future");
        }

        if self.expires_at <= self.issued_at {
            bail!("Anchor voucher expires_at must be greater than issued_at");
        }

        if self.expires_at.saturating_sub(self.issued_at) > MAX_VOUCHER_TTL_SECS {
            bail!("Anchor voucher TTL exceeds maximum allowed duration");
        }

        if now > self.expires_at {
            bail!("Anchor voucher expired (expired at {})", self.expires_at);
        }

        let public_key: PublicKey = self
            .anchor_node_id
            .parse()
            .context("Invalid anchor public key")?;

        if self.signature.len() != 128 {
            bail!("Invalid signature length: expected 128 hex chars");
        }

        let decoded = hex::decode(&self.signature)
            .map_err(|e| anyhow::anyhow!("Invalid hex signature: {e}"))?;
        if decoded.len() != 64 {
            bail!("Invalid signature byte length: expected 64 bytes");
        }
        let mut sig_bytes = [0u8; 64];
        sig_bytes.copy_from_slice(&decoded);

        let signature = Signature::from_bytes(&sig_bytes);

        let payload = Self::payload_string(
            &self.network_id,
            &self.anchor_node_id,
            &self.subject_node_id,
            &self.voucher_type,
            self.bytes_served,
            self.issued_at,
            self.expires_at,
        );

        match public_key.verify(payload.as_bytes(), &signature) {
            Ok(_) => Ok(true),
            Err(e) => bail!("Voucher signature verification failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anchor_voucher_round_trip() {
        let anchor_key = SecretKey::generate();
        let student_key = SecretKey::generate();
        let student_id = student_key.public().to_string();
        let trusted = vec![anchor_key.public().to_string()];

        let voucher = AnchorVoucher::issue(
            &anchor_key,
            "/p2pstud/sync/1",
            &student_id,
            "seeding",
            104_857_600,
            86400,
        )
        .expect("issue voucher");

        assert_eq!(voucher.subject_node_id, student_id);
        assert_eq!(voucher.bytes_served, 104_857_600);
        assert!(voucher.verify(&trusted, "/p2pstud/sync/1").expect("voucher should verify"));
    }

    #[test]
    fn test_tampered_anchor_voucher_rejected() {
        let anchor_key = SecretKey::generate();
        let student_key = SecretKey::generate();
        let student_id = student_key.public().to_string();
        let trusted = vec![anchor_key.public().to_string()];

        let mut voucher = AnchorVoucher::issue(
            &anchor_key,
            "/p2pstud/sync/1",
            &student_id,
            "uptime",
            50_000_000,
            3600,
        )
        .expect("issue voucher");

        // Tamper with bytes served
        voucher.bytes_served = 999_999_999;
        assert!(voucher.verify(&trusted, "/p2pstud/sync/1").is_err());
    }

    #[test]
    fn test_anchor_voucher_rejects_untrusted_cross_network_and_self_issuance() {
        let anchor_key = SecretKey::generate();
        let rogue_key = SecretKey::generate();
        let student_key = SecretKey::generate();
        let student_id = student_key.public().to_string();
        let trusted = vec![anchor_key.public().to_string()];

        // 1. Untrusted anchor rejected
        let rogue_voucher = AnchorVoucher::issue(
            &rogue_key,
            "/p2pstud/sync/1",
            &student_id,
            "seeding",
            1024,
            3600,
        )
        .unwrap();
        assert!(rogue_voucher.verify(&trusted, "/p2pstud/sync/1").is_err());

        // 2. Cross-network replay rejected
        let valid_voucher = AnchorVoucher::issue(
            &anchor_key,
            "/p2pstud/sync/1/privateA",
            &student_id,
            "seeding",
            1024,
            3600,
        )
        .unwrap();
        assert!(valid_voucher.verify(&trusted, "/p2pstud/sync/1/privateB").is_err());

        // 3. Self-issuance rejected
        let anchor_id = anchor_key.public().to_string();
        assert!(AnchorVoucher::issue(
            &anchor_key,
            "/p2pstud/sync/1",
            &anchor_id,
            "seeding",
            1024,
            3600,
        )
        .is_err());

        // 4. Excessive TTL rejected
        assert!(AnchorVoucher::issue(
            &anchor_key,
            "/p2pstud/sync/1",
            &student_id,
            "seeding",
            1024,
            MAX_VOUCHER_TTL_SECS + 1,
        )
        .is_err());
    }
}
