// src-tauri/src/p2p/relay.rs
// Helpers for building the RelayMode configuration used by the Iroh node.
// Default relay connects to Number 0's official global relay pool with automatic lowest-latency selection (EU: euc1-1).

use iroh::{RelayMode, RelayUrl};

/// Default Iroh public relay — Western Europe (EU) relay on Iroh 1.4 infrastructure.
pub const DEFAULT_RELAY_URL: &str = "https://euc1-1.relay.n0.iroh.link/";

/// European primary public relay on Iroh 1.4 infrastructure.
pub const EU_RELAY_URL: &str = "https://euc1-1.relay.n0.iroh.link/";

/// Validate that a user-configured remote URL uses `https://` and does not target
/// loopback, link-local, RFC1918 private, CGNAT, or local-only hostnames (AUDIT-45).
pub fn validate_https_remote_url(url_str: &str) -> anyhow::Result<url::Url> {
    let trimmed = url_str.trim();
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| anyhow::anyhow!("invalid URL '{}': {}", trimmed, e))?;

    if parsed.scheme() != "https" {
        anyhow::bail!("URL must use https:// scheme (cleartext HTTP is not permitted)");
    }

    let Some(host) = parsed.host() else {
        anyhow::bail!("URL must include a valid host");
    };

    match host {
        url::Host::Domain(d) => {
            let lower = d.to_ascii_lowercase();
            let clean = lower.trim_end_matches('.');
            if clean.is_empty()
                || clean == "localhost"
                || clean.ends_with(".localhost")
                || clean.ends_with(".local")
                || clean.ends_with(".internal")
            {
                anyhow::bail!("URL host '{}' is not permitted (local/internal host)", d);
            }
        }
        url::Host::Ipv4(ip) => {
            let octets = ip.octets();
            let is_cgnat = octets[0] == 100 && (octets[1] & 0xc0) == 64;
            if ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || ip.is_documentation()
                || is_cgnat
            {
                anyhow::bail!("URL IPv4 host '{}' is a restricted/private address", ip);
            }
        }
        url::Host::Ipv6(ip) => {
            let seg0 = ip.segments()[0];
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            if ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || is_ula
                || is_link_local
            {
                anyhow::bail!("URL IPv6 host '{}' is a restricted/private address", ip);
            }
            if let Some(v4) = ip.to_ipv4_mapped() {
                let octets = v4.octets();
                let is_cgnat = octets[0] == 100 && (octets[1] & 0xc0) == 64;
                if v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.is_multicast()
                    || is_cgnat
                {
                    anyhow::bail!("URL IPv4-mapped IPv6 host '{}' is restricted", ip);
                }
            }
        }
    }

    Ok(parsed)
}

/// Parse a single relay URL string into an `iroh::RelayUrl`.
/// Migrates obsolete Iroh 0.x URLs (e.g. `euw1-1.relay.iroh.network`) to the active Iroh 1.4 endpoint.
pub fn parse_relay_url(url_str: &str) -> anyhow::Result<RelayUrl> {
    let trimmed = url_str.trim();
    let s = if trimmed.is_empty()
        || trimmed.contains("iroh.network")
        || trimmed.contains("use1-1.relay")
        || trimmed.contains("euw1-1")
    {
        DEFAULT_RELAY_URL
    } else {
        trimmed
    };
    validate_https_remote_url(s)?;
    s.parse::<RelayUrl>()
        .map_err(|e| anyhow::anyhow!("invalid relay URL '{}': {}", s, e))
}

/// Build appropriate RelayMode based on configuration.
/// Defaults to `RelayMode::Default` (Number 0's full anycast relay map including EU, US, AP)
/// for automatic lowest-latency holepunching and fallback connectivity.
pub fn build_relay_mode(configured: &str) -> (RelayMode, String) {
    let trimmed = configured.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("default")
        || trimmed.eq_ignore_ascii_case("global")
    {
        return (RelayMode::Default, "Default Global Pool (Lowest Latency)".to_string());
    }

    if trimmed.eq_ignore_ascii_case("eu") || trimmed.contains("euw1-1") || trimmed.contains("euc1-1") {
        return match parse_relay_url(EU_RELAY_URL) {
            Ok(url) => (RelayMode::Custom(iroh::RelayMap::from(url)), EU_RELAY_URL.to_string()),
            Err(_) => (RelayMode::Default, "Default Global Pool (Lowest Latency)".to_string()),
        };
    }

    match parse_relay_url(trimmed) {
        Ok(url) => (RelayMode::Custom(iroh::RelayMap::from(url)), trimmed.to_string()),
        Err(e) => {
            tracing::warn!("Failed to parse custom relay URL '{}': {}. Falling back to RelayMode::Default.", trimmed, e);
            (RelayMode::Default, "Default Global Pool (Lowest Latency)".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_45_validate_https_remote_url_rejects_http_and_private_hosts() {
        assert!(validate_https_remote_url("https://euc1-1.relay.n0.iroh.link/").is_ok());
        assert!(validate_https_remote_url("http://euc1-1.relay.n0.iroh.link/").is_err());
        assert!(validate_https_remote_url("https://localhost/relay").is_err());
        assert!(validate_https_remote_url("https://127.0.0.1/relay").is_err());
        assert!(validate_https_remote_url("https://10.0.0.1/relay").is_err());
        assert!(validate_https_remote_url("https://192.168.1.1/relay").is_err());
        assert!(validate_https_remote_url("https://169.254.169.254/latest").is_err());
        assert!(validate_https_remote_url("https://[::1]/relay").is_err());
        assert!(validate_https_remote_url("https://[fe80::1]/relay").is_err());
    }
}
