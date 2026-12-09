/// Constant-time comparison so a wrong secret cannot be discovered by timing.
pub fn secret_eq(expected: &str, provided: &str) -> bool {
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn split_host(value: &str) -> (&str, Option<u16>) {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('[') {
        if let Some(idx) = rest.find(']') {
            let host = &rest[..idx];
            let after = &rest[idx + 1..];
            let port = after.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
            return (host, port);
        }
    }
    match value.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => {
            (host, port.parse::<u16>().ok())
        }
        _ => (value, None),
    }
}

/// Defends against DNS rebinding: only loopback Host values are accepted.
pub fn host_ok(value: Option<&str>, port: u16) -> bool {
    let Some(value) = value else {
        return false;
    };
    let (host, host_port) = split_host(value);
    let loopback = matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    );
    loopback && host_port.map(|p| p == port).unwrap_or(true)
}

pub fn origin_allowed(origin: &str, port: u16) -> bool {
    if origin.starts_with("chrome-extension://") {
        return true;
    }
    if origin == "null" {
        return false;
    }
    let Ok(parsed) = url::Url::parse(origin) else {
        return false;
    };
    if parsed.scheme() != "http" {
        return false;
    }
    let loopback = matches!(
        parsed
            .host_str()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "127.0.0.1" | "localhost" | "::1"
    );
    loopback && parsed.port_or_known_default() == Some(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_matches_only_exact() {
        assert!(secret_eq("abcd", "abcd"));
        assert!(!secret_eq("abcd", "abce"));
        assert!(!secret_eq("abcd", "abc"));
        assert!(!secret_eq("", ""));
    }

    #[test]
    fn host_must_be_loopback_and_port() {
        assert!(host_ok(Some("127.0.0.1:7845"), 7845));
        assert!(host_ok(Some("localhost:7845"), 7845));
        assert!(host_ok(Some("[::1]:7845"), 7845));
        assert!(!host_ok(Some("evil.example:7845"), 7845));
        assert!(!host_ok(Some("127.0.0.1:1"), 7845));
        assert!(!host_ok(None, 7845));
    }

    #[test]
    fn origin_rules() {
        assert!(origin_allowed("chrome-extension://abc", 7845));
        assert!(origin_allowed("http://127.0.0.1:7845", 7845));
        assert!(origin_allowed("http://localhost:7845", 7845));
        assert!(!origin_allowed("http://evil.example", 7845));
        assert!(!origin_allowed("https://127.0.0.1:7845", 7845));
        assert!(!origin_allowed("null", 7845));
    }
}
