//! helm-releases section 6: the Resources tab. What a manifest declares, and
//! ([`table`]) the tab over a fake cluster, by keystrokes.

use super::{parse_manifest, scoped};
use crate::k8s::cluster::discovery::DiscoveredKind;
use crate::k8s::object_ref::ObjectRef;
use kube::api::GroupVersionKind;

mod table;

fn kind(group: &str, kind: &str, plural: &str, namespaced: bool) -> DiscoveredKind {
    DiscoveredKind {
        gvk: GroupVersionKind::gvk(group, "v1", kind),
        plural: plural.into(),
        namespaced,
        verbs: Default::default(),
    }
}

fn kinds() -> Vec<DiscoveredKind> {
    vec![
        kind("", "Service", "services", true),
        kind("apps", "Deployment", "deployments", true),
        kind("", "ConfigMap", "configmaps", true),
        kind(
            "rbac.authorization.k8s.io",
            "ClusterRole",
            "clusterroles",
            false,
        ),
    ]
}

/// Each object with its group from `apiVersion` and the release's namespace
/// unless it names its own; `List` items too; documents without a kind or a
/// name skipped. A document that doesn't parse costs only itself - the
/// objects after it are still listed - and is counted, so the tab can say the
/// list may be incomplete.
#[test]
fn a_manifest_lists_its_objects() {
    let manifest = "apiVersion: v1\nkind: Service\nmetadata:\n  name: web\n---\n\
                    : not yaml: [\n---\n\
                    apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\n  namespace: edge\n\
                    ---\n# Source: empty.yaml\n---\napiVersion: v1\nkind: ConfigMap\nmetadata: {}\n\
                    ---\napiVersion: v1\nkind: List\nitems:\n- apiVersion: v1\n  kind: Secret\n  \
                    metadata:\n    name: web-tls\n";
    let parsed = parse_manifest(manifest, "shop");
    assert_eq!(
        parsed.targets,
        [
            ObjectRef::namespaced("", "Service", "shop", "web"),
            ObjectRef::namespaced("apps", "Deployment", "edge", "web"),
            ObjectRef::namespaced("", "Secret", "shop", "web-tls"),
        ]
    );
    assert_eq!(parsed.unreadable, 1, "the broken document");
}

/// A kind discovery reports as cluster-scoped loses the release's namespace.
#[test]
fn a_cluster_scoped_kind_has_no_namespace() {
    let role = ObjectRef::namespaced(
        "rbac.authorization.k8s.io",
        "ClusterRole",
        "shop",
        "web-reader",
    );
    assert_eq!(
        scoped(role, &kinds()),
        ObjectRef::cluster_scoped("rbac.authorization.k8s.io", "ClusterRole", "web-reader")
    );
    let service = ObjectRef::namespaced("", "Service", "shop", "web");
    assert_eq!(
        scoped(service.clone(), &kinds()),
        service,
        "namespaced stays"
    );
}
