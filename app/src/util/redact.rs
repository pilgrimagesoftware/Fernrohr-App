//! Scrubbing credentials out of text that came from upstream - a Kubernetes
//! API `Status` message, or what a kubeconfig's credential plugin printed -
//! before it reaches an MCP client, a log line, the UI or a public issue
//! (`agent-mcp`: Credential and error safety; `crate::k8s::error` for plugin
//! failures; `ui::report_issue::scrub`).
//!
//! It is a backstop, not the main defence: `error::ToolError` already passes
//! on nothing from an error but an API `Status`'s code, reason and message.
//! What it catches is a credential echoed inside that text:
//! - a PEM block, `-----BEGIN` to `-----END`;
//! - a URL's userinfo, `https://user:pass@host`;
//! - the value after a key naming a secret, however it's written: `token=x`,
//!   `password: x`, `"token":"x"` inside compact JSON, `&access_token=x` in a
//!   query, `--token x`;
//! - the word after `Bearer` or `Basic`;
//! - a bare JWT.
//!
//! It errs toward redacting: prose such as "invalid token: expired" loses
//! the word after the colon.

/// What every scrubbed value is replaced with.
pub(super) const REDACTED: &str = "[redacted]";

/// Schemes after which the next value is a credential: `Bearer <token>`.
const SCHEMES: &[&str] = &["bearer", "basic"];

/// Endings (lowercase) of a key whose value is a credential, so compound
/// keys - `refresh_token`, `x-api-key`, `client-key-data`, `clientKeyData`,
/// a presigned URL's `X-Amz-Signature` - match too.
const SECRET_KEY_ENDINGS: &[&str] = &[
    "token",
    "secret",
    "password",
    "passwd",
    "api-key",
    "api_key",
    "apikey",
    "private-key",
    "private_key",
    "key-data",
    "key_data",
    "certificate-data",
    "privatekey",
    "keydata",
    "signature",
    "authorization",
    "cookie",
];

/// Characters that end a value inside a word: JSON and query punctuation.
/// `=` and `:` are separators; the rest end whatever was pending.
const DELIMITERS: &[char] = &[
    '=', ':', '&', ',', ';', '{', '}', '"', '\'', '(', ')', '[', ']',
];

/// `text` with every credential-looking value replaced by [`REDACTED`].
/// Everything else - whitespace and punctuation included - is kept as it was.
pub(crate) fn redact(text: &str) -> String {
    redact_values(&redact_userinfo(&redact_pem(text)))
}

/// What the scan has seen that makes the next value a credential.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    /// A secret key; its value comes after `=` or `:` - or straight after,
    /// for a `--flag`.
    Key {
        flag: bool,
    },
    /// A secret key and its separator, or an auth scheme: the next value.
    Value,
}

fn redact_values(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending = Pending::None;
    // Inside a URL query - a `?` earlier in this run of non-whitespace - where
    // `&` ends a value.
    let mut in_query = false;
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if first.is_whitespace() {
            let end = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            in_query = false;
            continue;
        }
        // A value starts here unless a delimiter does: `=`/`:` after a key
        // (`--token=x`), or a `,` ending an empty one (`token=,`), which the
        // delimiter handling below settles. A quote opens a quoted value.
        let at_delimiter = DELIMITERS.contains(&first) && !matches!(first, '"' | '\'');
        let due = pending == Pending::Value || pending == (Pending::Key { flag: true });
        if due
            && !at_delimiter
            && !is_scheme(next_word(rest))
            && let Some(after) = take_value(rest, in_query, &mut out)
        {
            rest = after;
            pending = Pending::None;
            continue;
        }
        if DELIMITERS.contains(&first) {
            let width = first.len_utf8();
            out.push_str(&rest[..width]);
            rest = &rest[width..];
            pending = match (first, pending) {
                ('=' | ':', Pending::Key { .. } | Pending::Value) => Pending::Value,
                ('"' | '\'', pending) => pending,
                _ => Pending::None,
            };
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || DELIMITERS.contains(&c))
            .unwrap_or(rest.len());
        let word = &rest[..end];
        rest = &rest[end..];
        in_query |= word.contains('?');
        let lower = word.to_ascii_lowercase();
        let unflagged = lower.trim_start_matches('-');
        if is_scheme(word) {
            // `Authorization: Bearer <token>`: the scheme stays, its value goes.
            out.push_str(word);
            pending = Pending::Value;
        } else if is_secret_key(unflagged) {
            out.push_str(word);
            pending = Pending::Key {
                flag: lower.starts_with("--"),
            };
        } else if looks_like_jwt(&lower) {
            out.push_str(REDACTED);
            pending = Pending::None;
        } else {
            out.push_str(word);
            pending = Pending::None;
        }
    }
    out
}

/// The run of `text` up to whitespace or a delimiter.
fn next_word(text: &str) -> &str {
    let end = text
        .find(|c: char| c.is_whitespace() || DELIMITERS.contains(&c))
        .unwrap_or(text.len());
    &text[..end]
}

/// Whether `word` is an auth scheme, whose value follows it.
fn is_scheme(word: &str) -> bool {
    SCHEMES
        .iter()
        .any(|scheme| word.eq_ignore_ascii_case(scheme))
}

/// Redacts the value `text` starts with into `out`, returning what follows
/// it; `None` for empty `text`.
/// A quoted value runs to its closing quote, skipping escaped ones (or to the
/// end of the line, unclosed); an unquoted one runs to whitespace, or to `&`
/// in a query - so `password=abc:def` and `token=a,b` go whole.
fn take_value<'a>(text: &'a str, in_query: bool, out: &mut String) -> Option<&'a str> {
    let first = text.chars().next()?;
    if first == '"' || first == '\'' {
        let body = &text[1..];
        let mut escaped = false;
        let close = body.char_indices().find_map(|(at, c)| {
            if escaped {
                escaped = false;
                return None;
            }
            match c {
                '\\' => {
                    escaped = true;
                    None
                }
                '\n' => Some(at),
                c if c == first => Some(at),
                _ => None,
            }
        });
        let close = close.unwrap_or(body.len());
        out.push(first);
        out.push_str(REDACTED);
        let after = &body[close..];
        return Some(match after.strip_prefix(first) {
            Some(after) => {
                out.push(first);
                after
            }
            None => after,
        });
    }
    let end = text
        .find(|c: char| c.is_whitespace() || (in_query && c == '&'))
        .unwrap_or(text.len());
    out.push_str(REDACTED);
    Some(&text[end..])
}

/// Whether `key` (lowercase) names a credential.
fn is_secret_key(key: &str) -> bool {
    SECRET_KEY_ENDINGS
        .iter()
        .any(|ending| key.ends_with(ending))
}

/// `text` with each `-----BEGIN …-----` to `-----END …-----` span replaced;
/// one that never ends - a truncated log tail - is redacted to the end.
fn redact_pem(text: &str) -> String {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    const DASHES: &str = "-----";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(BEGIN) {
        out.push_str(&rest[..start]);
        out.push_str(REDACTED);
        let block = &rest[start..];
        rest = match block.find(END) {
            Some(end) => {
                let after_end = &block[end + END.len()..];
                match after_end.find(DASHES) {
                    Some(close) => &after_end[close + DASHES.len()..],
                    None => "",
                }
            }
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// `text` with the userinfo of every `scheme://user:pass@host` replaced.
fn redact_userinfo(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(scheme_end) = rest.find("://") {
        let authority_start = scheme_end + 3;
        out.push_str(&rest[..authority_start]);
        rest = &rest[authority_start..];
        let authority_end = rest
            .find(|c: char| matches!(c, '/' | '?' | '#') || c.is_whitespace())
            .unwrap_or(rest.len());
        let at = rest[..authority_end]
            .rfind('@')
            .or_else(|| raw_slash_userinfo_end(rest));
        if let Some(at) = at {
            out.push_str(REDACTED);
            rest = &rest[at..];
        }
    }
    out.push_str(rest);
    out
}

/// Where userinfo holding a raw `/` ends (`u:pa/ss@host`, not a valid URL
/// but what a hand-built one can look like): an `@` before whitespace after
/// a `user:` with no `/` - unless what follows the `:` up to the `/` is a
/// port, as in `host:443/path@x`.
fn raw_slash_userinfo_end(authority: &str) -> Option<usize> {
    let run = &authority[..authority
        .find(char::is_whitespace)
        .unwrap_or(authority.len())];
    let at = run.find('@')?;
    let (user, password) = run[..at].split_once(':')?;
    let before_slash = password.split('/').next().unwrap_or_default();
    let is_port = !before_slash.is_empty() && before_slash.bytes().all(|b| b.is_ascii_digit());
    (!user.contains('/') && !is_port).then_some(at)
}

/// A JWT: three dot-separated base64url segments, the first a JSON header
/// (`{"` encodes as `eyJ`).
fn looks_like_jwt(word: &str) -> bool {
    let segments: Vec<&str> = word.split('.').collect();
    segments.len() == 3
        && word.starts_with("eyj")
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

#[cfg(test)]
mod tests;
