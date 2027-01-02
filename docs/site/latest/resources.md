---
title: Browse resources
version: latest
---

# Browse resources

The Resource panel lists every kind of object a cluster serves. Opening a kind
opens a live list of its objects. This page covers finding a kind, reading a
list, choosing namespaces, and browsing events.

## Open a resource list

The Resource panel lists every kind the cluster reports, built-in kinds and
custom resources alike. To reach it from the keyboard, run **Focus Resources**
(<kbd>⌘0</kbd>).

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Move between kinds | <kbd>↓</kbd> and <kbd>↑</kbd> | Click a kind |
| Open the selected kind | <kbd>Enter</kbd> | Double-click it, or choose Open from its context menu |

The Workloads section ends with **Helm Releases**, which isn't a kind: it opens the list of the
cluster's Helm releases. See [Helm releases]({{ '/latest/helm/' | relative_url }}).

Opening a kind that already has a panel for the same cluster and namespace
scope focuses that panel instead of opening a second one. A list updates live:
rows appear, change and disappear as the cluster changes, with no refresh.

If you aren't allowed to list a kind, the panel shows the API server's refusal
where the rows would be.

## Move between groups and kinds

Kinds sit under sections in a fixed order: Workloads, Config, Network, Storage,
Cluster, Access Control and Custom Resources. A section with no kinds in this
cluster isn't shown. Each header shows how many kinds it holds.

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Collapse a section | <kbd>←</kbd> | Click its header |
| Expand a section | <kbd>→</kbd> | Click its header |
| Focus the filter | <kbd>/</kbd> | Click the filter box at the bottom of the panel |
| Clear the filter and return to the list | <kbd>Esc</kbd> | Click the ✕ in the box |

Custom Resources is split into subgroups headed by API group, in alphabetical
order. Every subgroup starts collapsed, and so does a group the cluster adds
later.

A collapsed section or subgroup shows how many kinds it holds beside its name.
Expanded, its rows show them instead.

| Command | Default key |
| --- | --- |
| Toggle Resource Group | <kbd>Space</kbd> |
| Collapse All Resource Groups | <kbd>⇧←</kbd> |
| Expand All Resource Groups | <kbd>⇧→</kbd> |

Toggling a group from a kind inside it collapses the group and moves focus to
its header. These keys don't act while the filter box has focus, and they leave
the top-level sections alone.

The filter matches a kind's label, name, plural and API group, ignoring case,
so `batch` finds the kinds in the `batch` group. A matching kind in a collapsed
section or subgroup is shown anyway, and clearing the filter puts everything
back as it was.

Fernrohr remembers which sections and subgroups you collapsed or expanded for
each context, including across restarts. When the panel opens on a context, or
you switch it to one, the groups are as you last left them there. A context you
have never changed starts with sections expanded and subgroups collapsed.

If the window has more than one cluster connection, a dropdown at the top of the
panel chooses which cluster's kinds it shows.

## Read a list

A list always has Name and Age, plus Namespace for a namespaced kind. Many kinds
add their own columns. A Services list, for example, adds type, cluster IP,
external IP and ports, a Deployments list adds replica counts, and a Namespaces
list adds status and labels (without the `kubernetes.io/metadata.name` label,
which only repeats the name). A kind with nothing extra to show has only the
base columns.

A custom resource list shows the columns its CRD declares for `kubectl get`
(`additionalPrinterColumns`), in the CRD's order. A CRD with a `Status` column
reading `.status.phase`, for example, adds a Status column. Columns `kubectl`
only shows with `-o wide` are left out, and so are ones that repeat Name,
Namespace or Age. A value of True, False or Unknown is shown beside a dot in its
tone, as Ready is below. To read a CRD you need permission to get
`customresourcedefinitions`; without it, or if the CRD declares no columns, the
list falls back to the columns below.

Any other kind, and a custom resource whose CRD declares no columns, gains these
columns once one of its objects reports `status.conditions`:

- **Ready** shows the `Ready` condition's status (True, False or Unknown) beside
  a dot in its tone. It appears only if some object has a `Ready` condition.
  Sorting ascending puts False first, so failures surface at the top.
- **Last transition** shows how long ago the `Ready` condition last changed, or
  without one, how long ago any condition last changed. It appears only if some
  object's conditions give a time, and sorts by that time.
- **Message** shows the `Ready` condition's message, coloured green for True,
  red for False and amber for anything else. Without a `Ready` condition, it
  shows the most recently changed condition's message, uncoloured.

Any list gains a **Controlled By** column, just before Age, once one of its
objects has an owner, and the Pods list always has one. It shows the object's
owner as `Kind/name`, such as `ReplicaSet/web-7d9f8b6c5d` for a pod or
`Deployment/web` for that ReplicaSet, followed by `+N` when it has N further
owners, such as `ReplicaSet/web-7d9f8b6c5d +1`.
It sorts by the owner's kind, then its name, so objects with no owner sort
first. To open the owner, see Open an object below.

A value wider than its column, such as a long name, label set or message, is cut
off with an ellipsis (…). Hover the cell to read the whole value in a tooltip.
From the keyboard, select the row and press <kbd>D</kbd>, or double-click it, to
read every value in the object's detail panel. Widening the column, or
double-clicking its divider to fit it, shows more. The Pods list, the Helm
releases list and the events browser cut off long values the same way.

- **Sort.** Click a column header to sort ascending, again for descending, and a
  third time to return to the default sort, which is the first column of the
  kind's default order. An arrow on the header shows the current sort. Numeric
  columns sort as numbers.
- **Filter.** Press <kbd>/</kbd> and type to narrow the rows to those with the
  text in any shown column, ignoring case. A column you have hidden isn't
  searched. When nothing matches, the column
  headers stay and the list reads "No rows match the filter". While the box holds
  text, the ✕ at its right clears it.
  The panel's context name sits to the right of the filter box, on the same
  line. A long name is shortened; hover it to read it in full. The namespace
  picker has its own row above, for a kind that has namespaces. While a panel
  is connecting, or can't list its kind, the context name is shown above the
  message instead.
- **Changes flash.** When the cluster adds, changes or deletes an object
  while you watch, its row briefly flashes green, yellow or red and fades. A
  deleted row stays for the flash, then goes. The first list, a reconnect's
  relist, and a change that leaves every column the same don't flash. The
  Pods list and the events browser flash the same way.
- **Column widths.** A list opens with each column fitted to its first rows,
  header included. After that, widths stay as they are while rows change, so a
  column you resized keeps its width. Press <kbd>=</kbd> (**Fit Columns to
  Contents**, also in the View menu) to fit every column to the rows shown now,
  or double-click a column's divider to fit that column alone. A panel restored
  with a layout keeps the widths it was saved with. The Pods list, the Helm
  releases list and the events browser open fitted the same way.
- **Resize and reorder.** Drag a column boundary to resize it, or drag a header
  to move it. Moving a column moves it in every list of that kind, as the next
  section describes.
- **Move the selection.** <kbd>↓</kbd> on a list with no selection picks the
  first row, and <kbd>↑</kbd> picks the last. Hovering never moves the
  selection.

Each tab is titled with the kind's plural name only, such as "Pods" or
"HTTPRoutes", and hovering the tab shows the kind's API group and version, such
as `apps/v1`. When two API groups have a kind of the same name, such as the
core Event and `events.k8s.io`'s Event, the grouped one's tab adds its group:
"Events · events.k8s.io".

### Choose the columns

Press <kbd>V</kbd> in a list, or click the columns button beside its search box,
to choose which columns it shows and in what order. **Choose Columns…** is also
in the command palette and the View menu. It works in object lists, the Pods
list, the Helm releases list and the events browser.

The dialog lists every column the list has now, in order. Some, such as Ready,
Message and Controlled By, join it once one of its objects needs them.

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Pick a column | <kbd>↑</kbd> <kbd>↓</kbd> | Click its row |
| Show or hide it | <kbd>Space</kbd> | Click its checkbox |
| Move it earlier or later | <kbd>⌥↑</kbd> <kbd>⌥↓</kbd> | **Move Up** and **Move Down**, or drag its header in the list |
| Go back to the default columns | <kbd>R</kbd> | **Reset to Defaults** |
| Close | <kbd>Esc</kbd> or <kbd>Enter</kbd> | **Done** |

Each change shows in the list at once. The choice belongs to the kind: hide
Node in one Pods list and it's hidden in the Pods lists of every context and
window, and after a restart. Column widths stay with each list, and a column you
show again opens at its default width.

- The column marked **Always shown** can't be hidden, because the list's default
  sort uses it.
- Hiding the column you sorted by returns the list to its default sort.
- A list from a [saved layout]({{ '/latest/windows-panels/' | relative_url }})
  opens with the columns it was saved with, and changes to it stay in that list.
  The dialog says so. **Reset** makes it follow the kind's choice again.

The tables inside a detail panel, such as a Node's pods or a Helm release's
history, keep their own columns.

### Open an object

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Open the object's detail | <kbd>Enter</kbd> or <kbd>D</kbd> | Double-click the row |
| Open it on its YAML | <kbd>Y</kbd> | Choose it from the command palette |
| Open it as an inactive tab | <kbd>⌘Enter</kbd> | <kbd>⌘</kbd>-click or middle-click the row |
| Open it in a new panel, even if it's open | <kbd>⇧Enter</kbd> | <kbd>⌥</kbd>-click the row, or choose **Open in New Panel** from its menu |
| Open its owner | <kbd>G</kbd>, choose the owner, <kbd>Enter</kbd> | Right-click the row and choose **Go to Owner…**, then click the owner |

**Go to Owner…** (**List: Go to Selected Object's Owner…**, or **Pods: Go to
Selected Pod's Owner…** in a Pods list) opens the same "Go to" picker a detail
panel's <kbd>G</kbd> does, listing the selected object's owners. Following one
opens its detail panel, or focuses it if it's already open, so a pod leads to its
ReplicaSet and that ReplicaSet's own list row or detail leads on to its
Deployment. The key hints show <kbd>G</kbd> once a listed object has an owner.
<kbd>G</kbd> typed into the filter box types a G.

Opening in the background leaves focus and the selection in the list. See
{{ '/latest/details/' | relative_url }} for what the detail panel shows.

A Pods list adds a few more routes. <kbd>Space</kbd> (**Pods: Quick Look**) opens
a popover on the selected pod showing its phase, ready containers, restarts,
age, node, IP, owner, each container's image and state, and its latest warning.
<kbd>↓</kbd> and <kbd>↑</kbd> move to the next or previous pod without closing
it, <kbd>Enter</kbd> opens the pod's detail, and <kbd>Esc</kbd> closes it.
Right-clicking a row selects it and opens a menu with Quick Look, Open Details, Open in New Panel,
Logs, YAML and Go to Owner…, which is greyed out for a pod with no owner.

### Key hints in a narrow panel

The row of key hints under a list wraps as the panel narrows. Past three lines,
it keeps only Filter, Describe and, where the list shows it, Open (Search and
Open object in the Events list), and adds a **⋯** button. The other keys still work while hidden: hover
**⋯** to list them, or press <kbd>Tab</kbd> to reach it and <kbd>↵</kbd> or
<kbd>Space</kbd> to open Key Hints. Widen the panel to see every hint again.

## Act on several objects

Check rows to act on several objects at once. Checking a row doesn't move the
selection, and the single-row commands such as <kbd>⌃D</kbd> keep acting on the
selected row alone, whatever else is checked.

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Check or uncheck the selected row | <kbd>X</kbd> | Click the row's checkbox |
| Check every row from the last one checked | <kbd>⇧X</kbd> | <kbd>⇧</kbd>-click a checkbox |
| Check all rows (Select All) | <kbd>⌘A</kbd> | Right-click a row, then **Check All Rows** |
| Uncheck all | **Checked: Uncheck All** in the command palette | The bar's ✕ button |

Check All Rows checks the rows the list shows, so with a filter applied it
checks only the rows that match. In the filter box, <kbd>⌘A</kbd> selects the
filter's text instead.

While rows are checked, a bar above the list counts them and offers each action
that every checked row's kind takes. The bar's buttons are icons, and hovering
one names its action. The same actions are in the command palette as
**Checked: …** commands. They have no default keys, and you can bind any of them
in `keymap.toml`.

| Action | Offered for | What it does |
| --- | --- | --- |
| View Logs | Pods | Opens a Logs panel for each pod. Past five pods it asks first. |
| Restart Rollout | Deployments, DaemonSets, StatefulSets | Restarts each rollout, as `kubectl rollout restart` does. |
| Rollback Rollout | Deployments, DaemonSets, StatefulSets | Goes back to each one's previous revision, as `kubectl rollout undo` does. |
| Scale | Deployments, StatefulSets, ReplicaSets | Asks for one replica count and sets it on each. |
| Cordon, Uncordon | Nodes | Marks each node unschedulable, or schedulable again. |
| Drain | Nodes | Cordons each node, then evicts its pods. |
| Label, Annotate | Any kind | Asks for a key and a value and sets them on each. An empty value removes the key. The key must be a valid Kubernetes key, such as `team` or `example.com/team`. |
| Copy Names | Any kind | Copies the names, one per line. |
| Copy YAML | Any kind | Copies the manifests, separated by `---`. A Secret's values stay hidden. |
| Delete | Any kind | Deletes each object. |

Every action that changes the cluster asks first, naming how many objects of
which kind, and any value it will set:

```text
Scale 2 Deployments to 3 replicas?
Set label team=platform on 3 ConfigMaps?
```

Delete and Drain can't be undone, so their question opens on Cancel and
<kbd>Enter</kbd> cancels. Confirm with <kbd>⌘⌫</kbd> (<kbd>Ctrl+Backspace</kbd>
off macOS), or <kbd>Tab</kbd> to the button. The others confirm with
<kbd>Enter</kbd>. <kbd>Esc</kbd> always cancels.

When the action finishes, a line above the list says how many objects it
succeeded for, and names each one that failed with the cluster's reason. One
failure never stops the rest. Dismiss the line with its ✕ button. A delete
unchecks what it deleted, and any other action leaves the rows checked.

Drain works like `kubectl drain` with no extra flags. It leaves DaemonSet pods and
static (mirror) pods alone. It doesn't evict two kinds of pod that `kubectl drain`
also refuses to: a pod no controller manages, because nothing would recreate it,
and a pod with an `emptyDir` volume, whose data would be lost. Each is reported as
not evicted. A PodDisruptionBudget can refuse an eviction, and Fernrohr keeps
retrying for 30 seconds before it reports that pod as not evicted. The node stays
cordoned, and its other pods are still evicted. If the node's pods can't be
listed, the report says the node is cordoned anyway.

Delete and Drain act only on the objects you checked. If one is deleted and
recreated under the same name before the request arrives, the new one is left
alone and reported. An object that is already gone is reported as already gone.

## Act on one object of a kind

Some actions mean something only for one kind. Select a row and press its key,
choose it from the row's right-click menu, or use the buttons in the object's
detail panel. Each is also in the command palette while that row or panel has
focus, and you can rebind any of them in `keymap.toml`. The hint row shows the
keys for whatever the selected object is offered.

| Kind | Action | Key | What it does |
| --- | --- | --- | --- |
| Pod, Service | Port Forward… | <kbd>⇧F</kbd> | Forwards one of its ports, asking which when it has several. Only a Running pod can be forwarded. |
| CronJob | Trigger Now… | <kbd>T</kbd> | Creates a Job from its job template now, as `kubectl create job --from=cronjob/my-cronjob` does. Its schedule is unchanged. |
| Job, CronJob | Suspend… / Resume… | <kbd>P</kbd> / <kbd>⇧P</kbd> | Sets or clears `spec.suspend`. Only the one that applies is offered. |
| Deployment | Pause Rollout… / Resume Rollout… | <kbd>P</kbd> / <kbd>⇧P</kbd> | Sets or clears `spec.paused`. Not offered for DaemonSets or StatefulSets. |
| PersistentVolumeClaim | Expand… | <kbd>⇧E</kbd> | Asks for a new size, larger than the current one, and sets it. |
| Node | Add Taint… | <kbd>⇧T</kbd> | Asks for a key, an optional value and an effect: `NoSchedule`, `PreferNoSchedule` or `NoExecute`. |
| Node | Remove Taint… | <kbd>⌥⇧T</kbd> | Asks which taint to remove when the node has several. |
| ServiceAccount | Create Token | <kbd>⇧K</kbd> | Requests a new token and shows it once. |
| Ingress | Open Host in Browser | <kbd>⇧O</kbd> | Opens the first rule's host, such as `https://app.example.com`. A wildcard host such as `*.example.com` names no one site, so it's passed over, and an Ingress with no other host isn't offered the action. |
| ExternalSecret, ClusterExternalSecret, Flux objects, Argo CD Application | Force Sync… | <kbd>⇧S</kbd> | Asks the controller to act on the object now by setting the annotation it watches. External Secrets syncs it (`force-sync`; `external-secrets.io/force-sync` on a ClusterExternalSecret, which needs a recent External Secrets release). Flux reconciles it (`reconcile.fluxcd.io/requestedAt` on any `*.toolkit.fluxcd.io` kind except notification Alerts and Providers, which don't reconcile). Argo CD refreshes it (`argocd.argoproj.io/refresh: normal`): it re-reads the source and compares, and deploys only if the Application syncs automatically, so the action is called Refresh there. Nothing else on the object changes. |

Every action that changes the cluster asks first, naming the object. Expand
can't be undone, because a claim can't be made smaller again, so its question
opens on Cancel and confirms with <kbd>⌘⌫</kbd>. The others confirm with
<kbd>Enter</kbd>. If the cluster refuses, the panel shows its reason. A
StorageClass that doesn't allow expansion is reported in the cluster's own
words. Each change applies only to the object you selected: if it was deleted
and recreated under the same name, the change is refused rather than applied to
the new one.

A token from Create Token is shown once, the same way a revealed Secret value is.
Copy it before you hide it or close the dialog, because it isn't kept anywhere,
written to disk or logged. To get another, choose Create Token again.

## Run saved commands

Pods, Deployments, StatefulSets, DaemonSets and Services offer **Run from Library…** and **Save to
Library…** in their row's right-click menu and the command palette. They run a saved exec command
on the resource, or save a new one from it. See {{ '/latest/exec-library/' | relative_url }}.

## Icons and status

Every kind has a full-colour icon from the Kubernetes community icon set. It
appears beside the kind's name in panel tabs and title bars, the Resource panel,
detail headers and links. A kind the set doesn't cover gets a fallback icon: one
for containers, one for custom resource instances and a generic one for anything
else. Icons are decorative. They never take keyboard focus and grow with the
text size. The About window credits the icon set.

Status columns show their text and are also coloured by severity, so a state
reads without relying on colour. A pod's phase and each container's state use
the success colour for Running and Succeeded, the info colour for Pending and
Waiting, and the danger colour for Failed, Error and CrashLoopBackOff.

## Choose namespaces

A namespaced list shows a namespace picker in its title bar, and its button
reads the current scope: a single name, a count such as `2 namespaces`, or "All
namespaces". The scope is saved with the panel. A new panel starts on its
context's default namespace.

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Open the picker | <kbd>N</kbd> | Click the namespace button |
| Narrow the list | Type; the filter has focus when the picker opens | Click the filter box |
| Toggle the highlighted namespace, or pick the highlighted set | <kbd>↓</kbd>, then <kbd>Enter</kbd> | Click it |
| Clear the filter, then close | <kbd>Esc</kbd>, then <kbd>Esc</kbd> again | Click away |

The picker stays open while you toggle several namespaces, and the filter is
empty each time it reopens. "All namespaces" is always listed first, followed by
your [namespace sets](#namespace-sets), each with how many namespaces it holds,
then the cluster's namespaces. Typing narrows the sets by name as well. Picking a
set switches the panel to it, so the panel follows the set from then on (see
[namespace sets](#namespace-sets)), and the button shows the set's name. A set that names namespaces the cluster no longer has still
applies to the ones that remain, and its count says so, for example
`2 of 3 namespaces`.

In a Pods list, <kbd>W</kbd> (**Pods: Filter to Selected Pod's Namespace**) scopes
that panel to the selected pod's namespace. <kbd>⇧W</kbd> (**Pods: Warp All to
Selected Pod's Namespace**) does the same for every namespaced panel in the
context and makes it the context's default, so panels opened later start there.
Cluster-scoped panels such as Nodes are never changed. Other lists bind <kbd>W</kbd>
(**List: Filter to Selected Object's Namespace**).

### Accounts limited to some namespaces

Some accounts may list a kind only in certain namespaces, not across the whole
cluster. When the cluster refuses to list a kind in every namespace, a list
scoped to particular namespaces lists each of them on its own and shows the
results as one list. Rows from a namespace your account can't read are left
out, and the namespaces you can read still show. If every chosen namespace is
refused, the list shows the cluster's refusal. This works the same in the Pods
list and in the list of any other kind.

A list scoped to "All namespaces" can't do this, because it doesn't know which
namespaces you may read. It says "Can't list pods in every namespace" (or the
kind in question) and asks you to choose namespaces in the picker. Choosing one
or more, or a [namespace set](#namespace-sets), lists them.

A Node's pod table always spans every namespace, so it shows the cluster's
refusal instead.

### Namespace sets

A namespace set is a named group of namespaces that you keep across launches.

| Command | Default key |
| --- | --- |
| Create Namespace Set… | <kbd>⌘⌥N</kbd> |
| Edit Namespace Set… | <kbd>⌘⌥E</kbd> |
| Switch Namespace Set… | <kbd>⌘⇧N</kbd> |
| Apply Namespace Set to Context… | <kbd>⌘⌥⇧N</kbd> |
| Remove Namespace Set… | No default key; use the command palette |

Creating a set starts it with the namespaces the focused panel is scoped to, so
you can name what is already on screen, and saving it switches that panel to the
new set. A set needs a name that no other set
uses and at least one namespace. Dismissing the editor saves nothing. The editor
lists the cluster's namespaces, filtered as you type, and marks the ones in the
set. A namespace the cluster doesn't have can stay in a set; it matches nothing
here. Removing a set asks for confirmation first.

**Switch Namespace Set…** opens a picker on the focused namespaced list. Sets
appear in the order you created them, with digits <kbd>1</kbd> to <kbd>9</kbd>
beside the first nine. Press a digit to apply that set, or use the arrows and
<kbd>Enter</kbd>. The tenth and later sets have no digit. <kbd>Esc</kbd> closes
the picker without changing anything. From a panel with no namespace scope, the
picker reports that it needs a namespaced list.

**Apply Namespace Set to Context…** applies a set to every namespaced panel in
the window's active context and makes it that context's default. Panels in other
contexts and cluster-scoped panels don't change.

A panel switched to a set follows it. Its namespace button shows the set's name,
and the panel follows any change to the set, in every window, and after a
restart:

- Adding or removing a namespace in the set changes what the panel shows.
- Renaming the set renames the button.
- Choosing namespaces by hand in the panel's picker, or picking "All namespaces",
  stops the panel following the set. It keeps the namespaces you chose, and the
  set and other panels don't change.
- Removing the set leaves the panel on the namespaces the set last held. The
  button then shows a count, such as `3 namespaces`.

A context's default set by **Apply Namespace Set to Context…** follows the set
in the same way, so a panel opened later in that context starts on the set as it
is then.

A scope you build by hand shows a count even when its namespaces are exactly a
set's, for example `team-a` and `team-b` picked one at a time. Pick the set
itself to have the panel follow it.

> Panels saved by Fernrohr versions before set following reopen on the
> namespaces they had, showing a count, even if those namespaces match a set.
> Switch the panel to the set again to have it follow.

## Browse events

The events browser lists every event the cluster retains that you may list,
newest first by last seen time. Its columns are last seen, type, reason,
involved object, message, count and source. It updates live and reads events
recorded through either event API.

Open it by opening Events from the Resource panel. The panel opens for that
cluster context rather than as a generic list. While the first list loads it
shows "Loading events…" with a spinner and a running count.

| Action | Keyboard | Mouse |
| --- | --- | --- |
| Search the visible columns, message included | <kbd>/</kbd> | Click the search box |
| Filter by type (Warning or Normal) | <kbd>T</kbd> | Use the type filter |
| Filter by object kind | <kbd>K</kbd> | Use the kind filter |
| Filter by reason | <kbd>R</kbd> | Use the reason filter |
| Clear all filters | <kbd>X</kbd> | Clear them individually or all at once |
| Pick namespaces | <kbd>N</kbd> | Click the namespace button |
| Open the involved object | <kbd>Enter</kbd> | Click the involved object |

Each filter is a multi-select offering the values present in the current
events. Filters combine with the panel's namespace scope and persist with the
panel, so a saved layout reopens with the same filters. Selecting an event shows
its whole message, which you can select and copy.

Sorting works like any list. The browser remembers the last sort you chose,
across contexts, windows and restarts, and a new browser starts with it. Until
you choose one, the sort is age ascending, which puts the newest events first.

*Summarizes the capability specs: `resource-browser`, `resource-group-navigation`, `resource-icons`, `namespace-sets`, `events-browser`, `bulk-object-actions`, `resource-specific-actions`.*
