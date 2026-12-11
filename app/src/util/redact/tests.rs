//! Each input the 2026-12-11 security review (S2) showed passing through,
//! plus the forms the first version already caught.

use super::*;

const JWT: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJhZG1pbiJ9.c2lnbmF0dXJl";

#[test]
fn a_bearer_token_is_scrubbed() {
    assert_eq!(
        redact("request had Authorization: Bearer abc123def"),
        format!("request had Authorization: Bearer {REDACTED}")
    );
    assert_eq!(
        redact("using bearer s3cr3t now"),
        format!("using bearer {REDACTED} now")
    );
}

#[test]
fn secret_key_value_pairs_keep_their_key() {
    assert_eq!(
        redact("failed: token=abc password:hunter2 user=alice"),
        format!("failed: token={REDACTED} password:{REDACTED} user=alice")
    );
    assert_eq!(
        redact(r#"{"client-key-data":"LS0tLS1CRUdJTi"}"#),
        format!(r#"{{"client-key-data":"{REDACTED}"}}"#)
    );
}

#[test]
fn a_bare_jwt_is_scrubbed_wherever_it_appears() {
    assert_eq!(
        redact(&format!("invalid token {JWT}, expired")),
        format!("invalid token {REDACTED}, expired")
    );
}

#[test]
fn ordinary_api_messages_pass_through_unchanged() {
    for message in [
        r#"pods "api-7d9f" not found"#,
        r#"deployments.apps "web" is forbidden: User "dev" cannot patch resource "deployments""#,
        "the server could not find the requested resource",
        "namespace: team-a, name: api.v1.example",
    ] {
        assert_eq!(redact(message), message);
    }
}

#[test]
fn whitespace_is_preserved() {
    assert_eq!(redact("  a\n\tb  "), "  a\n\tb  ");
}

#[test]
fn compact_json_from_an_exec_plugin_is_scrubbed() {
    assert_eq!(
        redact(r#"{"kind":"ExecCredential","status":{"token":"abc123"}}"#),
        format!(r#"{{"kind":"ExecCredential","status":{{"token":"{REDACTED}"}}}}"#)
    );
}

#[test]
fn a_query_string_secret_is_scrubbed() {
    assert_eq!(
        redact("GET https://host.example/x?a=1&access_token=abc123&b=2"),
        format!("GET https://host.example/x?a=1&access_token={REDACTED}&b=2")
    );
}

#[test]
fn url_userinfo_is_scrubbed() {
    assert_eq!(
        redact("proxy https://user:pass@proxy.example:3128/ refused"),
        format!("proxy https://{REDACTED}@proxy.example:3128/ refused")
    );
    assert_eq!(
        redact("https://host.example/path@not-userinfo"),
        "https://host.example/path@not-userinfo"
    );
}

#[test]
fn spaced_key_value_forms_are_scrubbed() {
    for (input, expected) in [
        ("password: hunter2 ok", format!("password: {REDACTED} ok")),
        ("token = abc ok", format!("token = {REDACTED} ok")),
        (
            r#""password": "hunter2""#,
            format!(r#""password": "{REDACTED}""#),
        ),
        ("--token abc --v=4", format!("--token {REDACTED} --v=4")),
        ("--token=abc", format!("--token={REDACTED}")),
    ] {
        assert_eq!(redact(input), expected, "{input}");
    }
}

#[test]
fn compound_keys_are_scrubbed() {
    for key in [
        "refresh_token",
        "x-api-key",
        "client-key-data",
        "Cookie",
        "id-token",
    ] {
        assert_eq!(
            redact(&format!("{key}: v4lue")),
            format!("{key}: {REDACTED}"),
            "{key}"
        );
    }
}

#[test]
fn a_pem_block_is_scrubbed_whole() {
    let pem = "-----BEGIN PRIVATE KEY-----\nMIIEv QIBAD\nANBgk\n-----END PRIVATE KEY-----";
    assert_eq!(
        redact(&format!("key was {pem} here")),
        format!("key was {REDACTED} here")
    );
    assert_eq!(
        redact("tail -----BEGIN CERTIFICATE-----\nMIIC cut off"),
        format!("tail {REDACTED}")
    );
}

#[test]
fn a_word_that_merely_mentions_a_key_keeps_the_next_word() {
    assert_eq!(redact("token is expired"), "token is expired");
}

/// Review of #528: a value that is due runs whole - to its closing quote,
/// to whitespace, or to `&` in a query - so nothing after a `:`, `,` or
/// space inside it leaks.
#[test]
fn a_due_value_is_redacted_whole() {
    for (input, expected) in [
        ("password=abc:def next", format!("password={REDACTED} next")),
        ("--password=se:cret", format!("--password={REDACTED}")),
        ("Bearer abc:def", format!("Bearer {REDACTED}")),
        ("token=abc,def", format!("token={REDACTED}")),
        (
            r#"{"password":"hello world"}"#,
            format!(r#"{{"password":"{REDACTED}"}}"#),
        ),
        (
            r#"{"token":"a\"b c"}"#,
            format!(r#"{{"token":"{REDACTED}"}}"#),
        ),
        ("password='x y' done", format!("password='{REDACTED}' done")),
        (
            "https://h.example/x?token=a:b,c&next=1",
            format!("https://h.example/x?token={REDACTED}&next=1"),
        ),
        ("token=, ok", "token=, ok".to_string()),
    ] {
        assert_eq!(redact(input), expected, "{input}");
    }
}

/// Review of #528, N1 and N2: camelCase key endings and presigned-URL
/// signatures.
#[test]
fn camel_case_keys_and_signatures_are_scrubbed() {
    for (input, expected) in [
        (
            r#"{"clientKeyData":"x1"}"#,
            format!(r#"{{"clientKeyData":"{REDACTED}"}}"#),
        ),
        ("privateKey: x1", format!("privateKey: {REDACTED}")),
        (
            "https://b.example/o?X-Amz-Signature=abc123&X-Amz-Date=1",
            format!("https://b.example/o?X-Amz-Signature={REDACTED}&X-Amz-Date=1"),
        ),
    ] {
        assert_eq!(redact(input), expected, "{input}");
    }
}

/// Review of #528, N3: userinfo holding a raw `/`, but not a port's path.
#[test]
fn userinfo_with_a_raw_slash_is_scrubbed() {
    assert_eq!(
        redact("https://u:pa/ss@h.example/x"),
        format!("https://{REDACTED}@h.example/x")
    );
    assert_eq!(
        redact("https://h.example:443/p@x"),
        "https://h.example:443/p@x"
    );
}
