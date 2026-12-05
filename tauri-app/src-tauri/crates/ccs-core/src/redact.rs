//! Port of C# `SecretRedactor`: same patterns and `[REDACTED]` marker.
use regex::Regex;
use std::sync::LazyLock;

static JSON_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)("(?:password|secret|token|apiKey|agentKey|authorization|clientSecret|refreshToken|accessToken)"\s*:\s*")([^"]*)(")"#).unwrap()
});
static BEARER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(Authorization\s*:\s*Bearer\s+)([^\s,;]+)").unwrap());
static AGENT_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(X-(?:CCS-)?Agent-Key\s*:\s*)([^\s,;]+)").unwrap());
static KEY_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(password|secret|token|api[_-]?key|agent[_-]?key|refresh_token|access_token)\s*=\s*([^&\s;]+)").unwrap()
});
static SENSITIVE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(password|secret|token|authorization|api.?key|agent.?key)").unwrap()
});

pub const REDACTED: &str = "[REDACTED]";

pub fn redact(value: &str) -> String {
    let value = JSON_SECRET.replace_all(value, "${1}[REDACTED]${3}");
    let value = BEARER.replace_all(&value, "${1}[REDACTED]");
    let value = AGENT_HEADER.replace_all(&value, "${1}[REDACTED]");
    KEY_VALUE
        .replace_all(&value, "${1}=[REDACTED]")
        .into_owned()
}

pub fn is_sensitive_key(key: &str) -> bool {
    SENSITIVE_KEY.is_match(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_csharp_secret_redactor() {
        assert_eq!(
            redact(r#"{"accessToken":"abc","name":"x","Password" : "p"}"#),
            r#"{"accessToken":"[REDACTED]","name":"x","Password" : "[REDACTED]"}"#
        );
        assert_eq!(
            redact("Authorization: Bearer eyJ.x.y, next"),
            "Authorization: Bearer [REDACTED], next"
        );
        assert_eq!(
            redact("X-CCS-Agent-Key: k1;"),
            "X-CCS-Agent-Key: [REDACTED];"
        );
        assert_eq!(
            redact("?code=1&access_token=abc&api-key=zz ok"),
            "?code=1&access_token=[REDACTED]&api-key=[REDACTED] ok"
        );
        assert_eq!(redact("nothing secret"), "nothing secret");
        assert!(is_sensitive_key("clientSecret"));
        assert!(is_sensitive_key("refresh_token"));
        assert!(!is_sensitive_key("endpoint"));
    }
}
