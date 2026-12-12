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

/// Security review 2026-12-11 S5: jump hops parse the way ssh reads them -
/// the user up to the last `@`, a comma chain as separate hops, a bare IPv6
/// address whole.
#[test]
fn jump_hops_parse_as_ssh_reads_them() {
    let (id, mut config) = tunnel();
    config.jump_hosts = vec![
        "svc@corp@inner.example.com".into(),
        "a@one.example.com,b@two.example.com:22".into(),
        "fd00::9".into(),
    ];
    let names = Names::collect(None, &[(id, config)]);
    let scrubbed = names
        .scrub("via inner.example.com, one.example.com and two.example.com, fd00::9 as svc@corp");
    for real in [
        "inner.example.com",
        "one.example.com",
        "two.example.com",
        "fd00::9",
        "svc@corp",
    ] {
        assert!(!scrubbed.contains(real), "{real:?} left in: {scrubbed}");
    }
}

/// S5: the home directory, the login name, the tunnel's name, and proxy,
/// TLS server name and OIDC issuer hosts are replaced too.
#[test]
fn identity_and_other_hosts_are_replaced() {
    let kubeconfig = Kubeconfig::from_yaml(
        "apiVersion: v1\nkind: Config\nclusters:\n  - name: c\n    cluster:\n      \
         server: https://api.example.com\n      proxy-url: http://proxy.example.com:3128\n      \
         tls-server-name: tls.example.com\ncontexts: []\nusers:\n  - name: u\n    user:\n      \
         exec:\n        apiVersion: client.authentication.k8s.io/v1\n        command: kubelogin\n        \
         args:\n          - --oidc-issuer-url=https://issuer.example.com/realms/x\n",
    )
    .expect("the fixture parses");
    let names = Names::collect(Some(&kubeconfig), &[tunnel()])
        .with_identity(Some("/home/alice".into()), Some("alice".into()));
    let scrubbed = names.scrub(
        "read /home/alice/.kube/config as alice via proxy.example.com, tls.example.com, \
         issuer.example.com; tunnel jump failed",
    );
    for real in [
        "/home/alice",
        "alice",
        "proxy.example.com",
        "tls.example.com",
        "issuer.example.com",
        "jump",
    ] {
        assert!(!scrubbed.contains(real), "{real:?} left in: {scrubbed}");
    }
    assert!(scrubbed.contains("~/.kube/config"), "{scrubbed}");
    assert!(scrubbed.contains("as user via"), "{scrubbed}");
}

/// The production read path, against files: names come from both, and a
/// missing file contributes none, and a kubeconfig that exists but
/// doesn't parse fails closed (S3).
#[test]
fn reading_takes_names_from_the_kubeconfig_and_tunnel_files() {
    let kubeconfig_path = crate::util::test_paths::temp_path("scrub-kubeconfig");
    std::fs::write(
        &kubeconfig_path,
        "apiVersion: v1\nkind: Config\nclusters:\n  - name: lab\n    cluster:\n      \
         server: https://api.lab.example.com:6443\ncontexts:\n  - name: lab\n    context:\n      \
         cluster: lab\n      user: admin\nusers:\n  - name: admin\n    user: {}\n",
    )
    .unwrap();
    let tunnels_path = crate::util::test_paths::temp_path("scrub-tunnels");
    let (id, config) = tunnel();
    crate::tunnel::store::TunnelStore::new(tunnels_path.clone())
        .create(&id, config, None)
        .unwrap();

    let scrubbed = Names::read_from(Some(&kubeconfig_path), &tunnels_path)
        .expect("both files read")
        .scrub("lab via api.lab.example.com and bastion.example.com");
    assert!(!scrubbed.contains("lab"), "{scrubbed}");
    assert!(!scrubbed.contains("bastion.example.com"), "{scrubbed}");

    let missing = crate::util::test_paths::temp_path("scrub-missing");
    let unscrubbed = Names::read_from(Some(&missing), &missing)
        .expect("a missing kubeconfig has no names")
        .scrub("lab");
    assert_eq!(unscrubbed, "lab");

    std::fs::write(&kubeconfig_path, "clusters: [unclosed\n").unwrap();
    assert!(Names::read_from(Some(&kubeconfig_path), &tunnels_path).is_err());
    let _ = std::fs::remove_file(kubeconfig_path);
    let _ = std::fs::remove_file(tunnels_path);
}
