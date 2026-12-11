//! Security pass 2, S5: a report's log tail is scrubbed of credentials and of
//! the reporter's context, cluster, user and host names, consistently.

use super::Names;
use crate::config::tunnels::TunnelConfig;
use kube::config::Kubeconfig;

fn kubeconfig() -> Kubeconfig {
    Kubeconfig::from_yaml(
        "apiVersion: v1\nkind: Config\nclusters:\n  - name: prod\n    cluster:\n      \
         server: https://api.prod.example.com:6443\n  - name: edge\n    cluster:\n      \
         server: https://[fd00::5]:6443\ncontexts:\n  - name: prod\n    context:\n      \
         cluster: prod\n      user: admin\n  - name: edge-west\n    context:\n      \
         cluster: edge\n      user: admin\nusers:\n  - name: admin\n    user: {}\n",
    )
    .expect("the fixture parses")
}

fn tunnel() -> (String, TunnelConfig) {
    (
        "t1".into(),
        TunnelConfig {
            name: "jump".into(),
            bastion_user: "deploy".into(),
            bastion_host: "bastion.example.com".into(),
            jump_hosts: vec!["ops@hop.example.com:2222".into()],
            ..Default::default()
        },
    )
}

#[test]
fn names_become_placeholders_consistently() {
    let names = Names::collect(Some(&kubeconfig()), &[tunnel()]);
    let log = "connecting prod via bastion.example.com\n\
               prod: GET https://api.prod.example.com:6443/api failed\n\
               edge-west reached [fd00::5]; deploy@bastion.example.com via ops@hop.example.com";
    let scrubbed = names.scrub(log);
    for real in [
        "prod ",
        "api.prod.example.com",
        "bastion.example.com",
        "hop.example.com",
        "edge-west",
        "fd00::5",
        "deploy",
        "ops@",
    ] {
        assert!(!scrubbed.contains(real), "{real:?} left in: {scrubbed}");
    }
    assert_eq!(
        scrubbed.matches("context-1").count(),
        2,
        "the same name, the same placeholder: {scrubbed}"
    );
    assert!(scrubbed.contains("context-2"), "{scrubbed}");
    assert!(scrubbed.contains("host-"), "{scrubbed}");
}

#[test]
fn a_name_inside_a_longer_word_is_left() {
    let names = Names::collect(Some(&kubeconfig()), &[]);
    assert_eq!(
        names.scrub("production prod-like prod"),
        "production prod-like context-1"
    );
}

#[test]
fn credentials_are_redacted_too() {
    let names = Names::default();
    let scrubbed = names.scrub("Authorization: Bearer abc.def.ghi token=hunter2");
    assert!(!scrubbed.contains("abc.def.ghi"), "{scrubbed}");
    assert!(!scrubbed.contains("hunter2"), "{scrubbed}");
}

/// The scrubbed copy a browser report points at holds exactly the scrubbed
/// text, readable by the user alone.
#[test]
fn the_saved_copy_is_the_scrubbed_text_and_private() {
    let path = super::save_copy("context-1 failed").expect("the copy saves");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "context-1 failed");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// Review of #509: names match whatever their case - a host in capitals, a
/// context spelt with a capital - still as whole names.
#[test]
fn names_match_ignoring_case() {
    let names = Names::collect(Some(&kubeconfig()), &[tunnel()]);
    let scrubbed = names.scrub("PROD via Bastion.Example.COM; Production stays");
    assert!(scrubbed.starts_with("context-1 via host-"), "{scrubbed}");
    assert!(scrubbed.ends_with("Production stays"), "{scrubbed}");
}

/// Security review 2026-12-11 S3: a kubeconfig that exists but can't be read
/// fails the scrub closed; no kubeconfig at all just has no names.
#[test]
fn an_unreadable_kubeconfig_fails_closed() {
    let unreadable: Result<Kubeconfig, &str> = Err("mapping values are not allowed here");
    assert!(super::kubeconfig_names(unreadable, true).is_err());
    let missing: Result<Kubeconfig, &str> = Err("no such file");
    assert!(matches!(super::kubeconfig_names(missing, false), Ok(None)));
    assert!(matches!(
        super::kubeconfig_names(Ok::<_, &str>(kubeconfig()), true),
        Ok(Some(_))
    ));
}
