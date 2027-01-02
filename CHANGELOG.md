
## 0.26.0 - 2027-01-02

### <!-- 0 -->🚀 Features
- Keep a column choice per kind in the workspace
- Apply a column choice to a list's columns
- Show each kind's column choice in its lists
- Give a loaded layout's lists their own columns
- Add the column chooser


### <!-- 1 -->🐛 Bug Fixes
- Update zbus for RUSTSEC-2026-0740 and RUSTSEC-2026-0752
- Keep a held key from pressing a dialog's buttons
- Never answer from a shortcut held since before
- Open Set Tunnel on the current tunnel
- Keep a held key from pressing a dialog's close button
- Keep an unmarked repeat from answering on X11
- Mark a hinted command that has no key as unbound
- Let new default keys reach existing keymap.toml files
- Keep comments around entries the upgrade drops
- Don't name a removed key in the approval question
- Don't panic upgrading a file that starts with a BOM
- Make the release Overview copyable and its dates readable
- Agree every count with its noun
- Scroll the chooser to its cursor; flip once per Space
- Scroll the editor to the focused section
- Keep the chooser's buttons and keys in reach
- Ignore a click whose press came before arming
- Give same-named printer columns their own ids


### <!-- 10 -->💼 Other
- Upgrade gpui-kit from 0.13.0 to 1.2.0
- Bump tokio from 1.55.0 to 1.55.1
- Bump rustix from 1.1.6 to 1.1.7
- Bump flate2 from 1.1.11 to 1.2.0
- Bump uuid from 1.29.3 to 1.30.0
- Bump rmcp from 3.16.0 to 3.17.1


### <!-- 3 -->📚 Documentation
- Describe choosing a list's columns
- Say the chooser lists the columns a list has now
- Name the current gpui in the key context note


### <!-- 6 -->🧪 Testing
- Cover an Enter held from before an agent's question
- Cover Copy Overview's hint without its key
- Wait for a prompt to post before flushing


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge branch '569-helm-overview-copy' into 570-unbound-keys



## 0.25.0 - 2026-12-28

### <!-- 0 -->🚀 Features
- Log what happens to each approval question
- Show a release's resources as a real table


### <!-- 1 -->🐛 Bug Fixes
- Scroll a long connection error and add Copy
- Keep a manual tunnel's prompt readable
- Draw values and manifests in the code font, copy with c
- Forget revealed text when the connection drops
- Withdraw a question whose call went while it opened
- Withdraw an approval dialog by its own id
- Warn when an approval dialog can't be withdrawn
- Show a release's history as a real table
- Say why Enter opens nothing in a release's resources
- Keep why a key did nothing apart from failed actions
- Update zbus for RUSTSEC-2026-0724


### <!-- 10 -->💼 Other
- Bump rmcp from 3.15.0 to 3.16.0
- Bump tokio from 1.54.2 to 1.55.0
- Bump notify-rust from 4.19.0 to 4.19.1
- Bump libc from 0.2.191 to 0.2.192
- Bump uuid from 1.26.1 to 1.29.3


### <!-- 6 -->🧪 Testing
- Cover a late answer to an earlier reveal
- Share one TLS server config helper



## 0.24.0 - 2026-12-19

**Note:** MCP allowances granted with "Allow until this client exits" (client scope) now last while the client runs. The 15-minute idle limit no longer applies to them; they end when the client exits or you end the hold in the Connections window.

### <!-- 0 -->🚀 Features
- Monospace command and radio mode selector in the editor
- Name where each connection came from
- Panels follow the namespace set they're switched to
- Show each object's owner and go to it from the row


### <!-- 1 -->🐛 Bug Fixes
- Say when a session-scoped connection ends with a per-request client's call
- Keep client-scope holds until the client exits
- Hedge the per-request session note
- Retry the login-shell PATH after a failed lookup
- Keep restored panels detached after a hand pick
- One term for agent holders; name kept holds and the client-scope key
- Make namespace set ids random UUIDs
- Show how long a client-scoped allowance has been held
- State the allowance has no time limit, without recommending it


### <!-- 10 -->💼 Other
- Bump getrandom from 0.4.3 to 0.4.4
- Bump rmcp from 3.12.1 to 3.15.0
- Bump tokio from 1.54.1 to 1.54.2
- Bump rustls from 0.23.48 to 0.23.49
- Bump http from 1.5.0 to 1.6.0


### <!-- 3 -->📚 Documentation
- Say where credential plugins are found
- Describe panels following their namespace set
- Document the Controlled By column and Go to Owner
- Describe the owner column's single +N count


### <!-- 6 -->🧪 Testing
- Cover following, detaching and restoring set references



## 0.23.0 - 2026-12-12

### <!-- 0 -->🚀 Features
- Answer a manual tunnel from the Connections window
- Desktop notifications for prompts that need the user


### <!-- 1 -->🐛 Bug Fixes
- Give the AppImage launcher mode 0755
- Pass the release tag to upload scripts through env
- Don't restore closed contexts when an agent needs a window
- Move serde off the yanked 1.0.229 pin to 1.0.230
- Count an ended agent's lingering hold when closing a window
- Catch secrets in compact JSON, URLs, PEM and spaced forms
- Don't attach a log the kubeconfig names weren't scrubbed from
- Scrub more identifying names; parse jump hops like ssh
- Pidfiles name their writer and the forward's start time
- Ready an ssh forward on ssh's own listening report
- Redact a due value whole, not up to its first delimiter
- Start focus where each confirmation tier wants it
- Check approval before reopening a window for an agent
- Keep a stray click from answering or dismissing a request
- Only a held key's own release lets go of an approval's hold
- Delete scrubbed log copies nothing needs
- Don't block on the permission prompt; cancel stale reauth timers


### <!-- 10 -->💼 Other
- Bump rmcp from 3.12.0 to 3.12.1
- Bump serde_json from 1.0.154 to 1.0.157
- Bump rustls from 0.23.46 to 0.23.48
- Bump rcgen from 0.14.10 to 0.14.12
- Pin gpui-terminal to the v0.5.0 tag


### <!-- 2 -->🚜 Refactor
- Use literal_key for fallback keys and has_global in forget_agent_context
- Split consts.rs and mcp/server.rs under 500 lines
- Test the scrub read path and type the gh lookup
- One case-insensitive Query for every list filter


### <!-- 3 -->📚 Documentation
- Document desktop notifications


### <!-- 4 -->⚡ Performance
- Build each drawn row's text once


### <!-- 6 -->🧪 Testing
- Install the aws-lc-rs provider in the TLS test stubs
- Reap the killed forward before checking its group is gone
- Cover the manual-tunnel hints; tidy review nits
- Cover withdrawal on quit and a later deactivation


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Move the Homebrew job into a dispatchable workflow
- Scope the tap token to contents: write



## 0.22.0 - 2026-12-04

### <!-- 0 -->🚀 Features
- Ask before closing a window an agent shares a context with
- Search the Logs panel with highlights and next/previous


### <!-- 1 -->🐛 Bug Fixes
- Bind ssh forwards to loopback and refuse a squatted port
- Drop format and private-use characters from client names
- Parse a kubeconfig server URL instead of splitting it
- Cap MCP sessions per launching client
- Keep ssh key files private and sweep orphans at startup
- Scrub the attached log tail before it goes public
- Show a ConfigMap write's new value whole in its approval
- Revoke an agent's client allowance on disconnect
- Arm agent approval keys only after the dialog has been up
- Ask before load_layout replaces, and hide unusable contexts
- Name the client an allowance is for, and ignore subreapers
- Move a restored frame wholly onto its display
- Drag the title bar while a dialog is open
- Don't ask to disconnect a failed context on close
- Ask before a failed context's tunnel stops on close
- Name only usable contexts in load_layout's placeholders
- Forget a lingering hold's allowance when it is released
- Require ssh to outlive the first answer on its port
- Clean a client's process name before showing it
- Scrub names in any case; never fall back to the raw log
- Open table panels with columns fitted to their first rows
- Open the events browser fitted too
- Never save over a config file that could not be read
- Don't panic on an empty or stale context list
- Drop a connection observer when its attempt is replaced
- Show tunnel store errors in plain English and surface failures
- Log object-list poll and Helm detail fetch failures
- Log fire-and-forget results lost to a closed window or panel
- Save renewed OIDC tokens off the async thread; log memory-only secrets
- Highlight the copy Duplicate makes again
- Log Helm fetch failures by release, not by Secret


### <!-- 10 -->💼 Other
- Bump addressable from 2.9.1 to 2.10.0 in /docs/site
- Bump rmcp from 3.11.0 to 3.12.0


### <!-- 2 -->🚜 Refactor
- One saved form for list sorts
- Route keybinding fallbacks through one helper
- Match crate-owned enums without a wildcard arm
- Small idiom fixes
- Match Target variants explicitly in pods_at
- Signal process groups and read ppid without subprocesses
- Share is_executable, the pidfile sweep loop and clamped row stepping


### <!-- 3 -->📚 Documentation
- Describe off-screen restore and closing a failed context
- Say where ssh reads a tunnel's key and where it listens
- Describe column widths at open and the = key
- Document searching the Logs panel


### <!-- 4 -->⚡ Performance
- Cache the exec library's filtered list and lowercase queries once


### <!-- 6 -->🧪 Testing
- Wait for a test tunnel's forward to start before asserting
- Update the layout integration test for S11
- Check the search keys against the full registry



## 0.21.0 - 2026-11-30

### <!-- 0 -->🚀 Features
- Let the user choose a connection's scope: this session or this client


### <!-- 1 -->🐛 Bug Fixes
- Keep a client's connections across its per-request sessions
- Read a session's client from the kernel; share holds across its sessions
- Keep a three-button confirmation's buttons inside the dialog



## 0.20.0 - 2026-11-26

### <!-- 0 -->🚀 Features
- List refused kinds namespace by namespace
- Watch one namespace's pods for Controls and Used By
- Namespace fallback for the Pods list and pod detail
- Upgrade gpui-kit to 0.11.0 through the Fernrohr fork **[BREAKING]**


### <!-- 1 -->🐛 Bug Fixes
- Move namespace subscribers off a refused cluster-wide watch
- Leave release bookkeeping out of the notes
- Resolve the RustSec vulnerabilities cargo audit reports
- Log errors that were silently dropped
- Replace a moved follow's observer instead of leaking it
- Require rustix 1.1.6 (RUSTSEC-2026-0486)
- Follow a ReplicaSet only to an apps Deployment
- Open an Ingress link only on the host it shows
- Create the ssh identity file private in one step
- End ssh's options before the bastion destination
- Keep a credential plugin's output out of error text
- Create config files and the app log owner-only
- Drop a connection that sends no request after its hello
- Route the remaining kube error text through describe
- Refuse a jump host whose user or host starts with '-'
- Keep a credential plugin's output out of the watch retry log
- Keep a settings file that fails to parse, and save atomically
- Log a saved dock layout that won't load instead of panicking
- End a k8s port-forward's connections when it stops; pause on accept errors
- Read ssh's flags when deciding a pid is our forward
- Share the in-memory secret fallback across the process
- Log a k8s port-forward connection task that panicked
- Check every hop in a comma-joined jump host entry


### <!-- 10 -->💼 Other
- Ignore jiff major updates until k8s-openapi moves to jiff 1
- Pin gpui-terminal to its v0.3.0 release
- Bump minor, not major, on breaking changes before 1.0


### <!-- 2 -->🚜 Refactor
- One group-and-kind check instead of hand-rolled ones
- Parse revision status once; one current-revision helper
- Identify owner and action kinds by group and kind
- Share the keyboard-follow, key lookup and picker wiring
- One helper opens every panel kind in the center
- One stream state instead of three fields
- Parse the pod phase once into PodPhase
- A typed renewal error, and distinct lock failures
- Small idiom fixes from the smell review


### <!-- 3 -->📚 Documentation
- ADR-0004 for the gpui-kit fork; menu hover behaviour
- State that cargo audit and Dependabot lose sight of gpui-kit
- Stop naming the removed AllocatedPort in a comment


### <!-- 4 -->⚡ Performance
- Write the library off the UI thread
- Check a pid's liveness without forking kill


### <!-- 6 -->🧪 Testing
- Wait for the object before reading Controls
- Name credential-plugin test markers as markers
- Compare round-tripped keystrokes, not strings


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Limit the CI workflow's token to read-only contents
- Run cargo audit on pull requests, develop, master and weekly
- Drop stale UNWIRED markers and dead-code allows
- Drop allow(dead_code) from items that are used
- Drop a duplicate cfg(unix) on mod server



## 0.19.0 - 2026-11-25

### <!-- 0 -->🚀 Features
- Show the pods that mount a PersistentVolumeClaim
- Restore a window onto the display it was saved on
- Scope shared kind watches to a namespace


### <!-- 1 -->🐛 Bug Fixes
- Make stale-binding Remove an icon button
- End clipped table cells with an ellipsis and show the full value
- Leave room for the Helm status icon when clipping
- Refresh the context list when the kubeconfig changes
- Keep exclusions and focus correct across a context reload
- Say Controls can't list pods when the Pods watch is refused
- Show a refused Pods list and clear the refusal on restart


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.18.0



## 0.18.0 - 2026-11-24

### <!-- 0 -->🚀 Features
- List the objects a resource controls


### <!-- 1 -->🐛 Bug Fixes
- Put the context beside each list panel's search box
- Name the context in list panels that can't list
- Sort the Contexts submenu alphabetically
- Fail a command tunnel stuck at a prompt instead of hanging
- Retry transient startup failures before giving up
- Move Open Logs by Label to the View menu


### <!-- 4 -->⚡ Performance
- Draw lines from the view instead of copying the buffer


### <!-- 6 -->🧪 Testing
- Make the release-watch upgrade test independent of watch batching
- Hold the unreachable port so no other test can take it
- Say how each platform treats the held port


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.17.0



## 0.17.0 - 2026-11-20

### <!-- 0 -->🚀 Features
- List unavailable commands disabled, with the reason
- Retry a failed connection from the status bar and palette
- Let agents hold a context's connection
- Give each MCP client one session with the app
- Connect contexts for the agent's session, not a window
- Ask before showing an agent-only context in a window
- Plumbing for the Connections window
- Add the Connections window
- Mark contexts an agent also uses


### <!-- 1 -->🐛 Bug Fixes
- Offer sidecar containers in Logs, Shell and Port Forward pickers
- Clamp saved window bounds onto a connected display
- Check saved bounds against the primary display on macOS
- Retry a failed connection in place, whoever holds it
- Dim Reconnect Failed Contexts when nothing failed; name Helm entries
- Refuse holds for agents whose session has ended
- An ended session's approval holds nothing; open_panel opens a window
- Decide open_panel's approval in the same step that shows
- Keep agent-held connections and their tunnels in quiet mode
- Spare only the forwards live sessions use in the leftover sweep


### <!-- 10 -->💼 Other
- Bump rmcp from 3.8.0 to 3.10.0
- Bump jsonpath-rust from 1.0.11 to 1.0.13
- Bump flate2 from 1.1.10 to 1.1.11
- Bump notify-rust from 4.18.2 to 4.19.0


### <!-- 2 -->🚜 Refactor
- Read agent names from LiveAgents


### <!-- 6 -->🧪 Testing
- Make the command-timeout output check independent of startup
- Share the ETXTBSY retry with the exec-plugin and fake gh tests
- Stopping MCP with the last window ends the agent's hold and tunnel
- Register test agents as live now that holds require it


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.16.0



## 0.16.0 - 2026-11-14

### <!-- 0 -->🚀 Features
- Show when an object's conditions last changed
- Draw the panel's notes apart from log output
- Run the user's helm CLI for release actions
- Accept Helm 3 and 4
- Decode Helm release payloads
- Disconnect All and Disconnect Others
- Watch a context's Helm releases
- Helm Releases list panel
- Release detail panel with Overview, History and Notes
- Force Sync for External Secrets, Flux and Argo CD objects
- Values and Manifest tabs, hidden until revealed
- Selectable Notes, Values and Manifest lines
- Roll back and uninstall releases
- Documentation command and status-menu Help items
- Distinguish sidecar containers
- Resources tab on a release's panel


### <!-- 1 -->🐛 Bug Fixes
- Confirm the close button like the status bar's Disconnect
- Save the dock layout when a confirmed close closes
- Open status-menu windows at the last window's geometry
- Hide the x1 count on one-off events
- Remember collapsed groups per context
- Show a CRD's printer columns in its list
- Scroll long log lines sideways
- Record only the fold that changed
- Show Set Tunnel for Context disabled with nothing selected
- Fit columns to the text as drawn
- Show labels in the namespace list
- Icon Edit button, Port Forwards heading, usage on the row
- Compare key contexts as predicates in conflicts
- Treat identifiers on one element as overlapping scopes
- Group kind-action gates per kind, guard the default keymap
- Kill helm's group on cancel and harden the kubeconfig dir
- Keep payload text out of decode errors; hold notes as SecretValue
- No misleading key on a capsule's Disconnect Others
- FakeCluster label `!=`, refuse other syntax; decode off workers
- Drop the list's table observer with its subscription
- Show chart notes as plain text, never Markdown
- Group the Helm Releases panel's key contexts
- Declare the release panel's key context standalone
- Word Argo CD's Force Sync as a refresh; skip Flux Alert/Provider
- Keep only Helm's Source comment on a redacted Secret
- Don't hang counting a manifest with a broken document
- Re-export NewWindow only where the status menu uses it
- Read each manifest document alone; bound Resources' checks
- Keep the live test out of CI and guard the profile it deletes


### <!-- 10 -->💼 Other
- Bump nokogiri from 1.19.4 to 1.19.5 in /docs/site
- Bump log from 0.4.34 to 0.4.35
- Bump kube, kube-runtime to 5.0.0 and k8s-openapi to 0.29.0
- Bump rmcp from 3.7.0 to 3.8.0
- Bump addressable from 2.9.0 to 2.9.1 in /docs/site
- Bump objc2 from 0.6.4 to 0.6.5


### <!-- 2 -->🚜 Refactor
- Typed actions with -- before the release, per-app run slots


### <!-- 3 -->📚 Documentation
- Add the Requirements note for Rollback and Uninstall
- V0.16 documentation snapshot


### <!-- 4 -->⚡ Performance
- Parse printer column paths once
- Track the widest log line as lines arrive


### <!-- 6 -->🧪 Testing
- Give the timeout test room to start its script
- The palette opens from a focused Logs or detail panel
- Wait on a deadline in the action window tests
- Live integration test on a throwaway minikube profile
- Avoid Text file busy when running fake helm


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.15.0



## 0.15.0 - 2026-10-30

### <!-- 0 -->🚀 Features
- Show label selectors readably and explain their forms
- Bind Open Logs by Label… to secondary-shift-l by default
- Let a typed label panel start over with ctrl-l or its clear button
- Start metadata.managedFields folded
- Parse ANSI escapes in log lines as they arrive
- Draw log lines in their ANSI colours and weights
- Give every single-line text field a clear button
- Give the label selector field the shared clear button
- List namespace sets in every namespace picker
- Let the endpoint stop and start again while the app runs
- Keep running in the menu bar when the last window closes (macOS)
- Flash rows that a watch event adds, changes or deletes
- Tabs across the top, section cards and data-font hints


### <!-- 1 -->🐛 Bug Fixes
- Add Select All to list panels
- Run the list menu's Check All Rows through the panel
- Keep the header when the filter matches nothing
- Stack the header's title above its hints when the panel is too narrow
- Show the Edit hint in object detail headers
- Keep the Report Issue form together at the top of the window
- Let Description take the Report Issue window's spare height
- Title every kind's list by its plural alone
- Qualify a title only when two groups share a kind name
- Show a group's count only while it's collapsed
- Keep a deleted row's flash ghost inert
- Build the status menu model only where it's drawn, and for tests
- Re-export OpenContextWindow only where the status menu is built


### <!-- 10 -->💼 Other
- Bump jiff from 0.2.37 to 0.2.38
- Bump rustls from 0.23.45 to 0.23.46
- Bump tokio from 1.53.2 to 1.53.3
- Bump schemars from 1.2.2 to 1.2.3
- Bump rmcp from 3.5.1 to 3.7.0
- Bump tokio from 1.53.3 to 1.54.1
- Bump parking_lot from 0.12.5 to 0.13.0


### <!-- 2 -->🚜 Refactor
- Move the row context menu to pods_table/menu.rs
- Move the table's sort impl to table/sort.rs
- Move the panel's sync_table to panel/sync.rs


### <!-- 3 -->📚 Documentation
- Document Select All in list panels
- Say what the list filter matches and shows when nothing does
- Say how a detail header fits a very narrow panel
- Explain label selector forms and how Fernrohr shows them
- Describe list tab titles and their API group tooltip
- Give Open Logs by Label…'s default key
- Say when a Resource panel group shows its count
- Describe starting a label Logs panel over
- Note that managedFields starts folded in the YAML view
- Say coloured log output shows in colour
- Mention the filter box's clear button
- Describe namespace sets in the namespace picker
- Describe quiet mode and record the macOS status item decision
- Describe list rows flashing for changes
- Describe the Settings window's tabs and cards
- Cut the v0.15 snapshot
- Accept ADR-0001


### <!-- 6 -->🧪 Testing
- Pin Open Logs by Label…'s key as unique where it applies
- Record container log requests in the fake cluster
- Wait for the object to load before pressing e in its panel
- Name the pod, not its uid, in the relist flash assert


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.14.0



## 0.14.0 - 2026-10-16

### <!-- 0 -->🚀 Features
- Print help, version and usage errors instead of starting the app
- Add a key-hint row that collapses past three lines
- Collapse the detail headers' and list panels' key hints
- The library's entries, targets and validation
- Store the library in exec-library.toml
- Resolve a target's pods and container
- Run a library entry's command in the shell panel
- Run an entry, choosing among its pods
- The Exec Library window and entry dialog
- Run from and save to the library on a resource


### <!-- 1 -->🐛 Bug Fixes
- Exit fernrohr mcp when its client goes away (#253)
- Let Enter and Space activate a focused hint-row overflow control
- Keep a collapsed pod detail header within three lines
- A library file that can't be read stays untouched


### <!-- 10 -->💼 Other
- Bump notify-rust from 4.18.1 to 4.18.2
- Bump gpui-terminal from v0.2.1 to v0.2.2
- Bump tokio-rustls from 0.26.5 to 0.26.6
- Bump getrandom from 0.3.4 to 0.4.3
- Bump serde_json from 1.0.151 to 1.0.154


### <!-- 3 -->📚 Documentation
- Note fernrohr --help and that fernrohr mcp ends with its client
- Describe collapsed key hints in narrow panels
- The exec library page, and links from shells and resources


### <!-- 6 -->🧪 Testing
- Check fernrohr mcp exits with its client on the built binary
- Cover collapsed key hints in each panel and the shell row


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.13.0
- Run a docs-check job on every pull request
- Skip the code checks on docs-only pull requests



## 0.13.0 - 2026-10-14

### <!-- 0 -->🚀 Features
- Batch cluster calls for checked objects
- Check list rows and act on them together
- Show Check's key in the list panels' hint rows
- Open a resource again in a new panel
- A context menu on panel tabs
- Kind-specific actions' rules and cluster calls
- Kind actions from a list row, by key and context menu
- Kind actions in detail panels; Port Forward only for a running pod


### <!-- 1 -->🐛 Bug Fixes
- Drain leaves emptyDir pods, evicts by UID, says when it cordoned
- Delete only the listed objects, and tell already gone apart
- Copy YAML reports what it can't copy; check keys in the prompt
- Dial again when retrying a failed connection
- Honor NO_PROXY, and say what a connect timeout means
- Never show or log a proxy's credentials
- Safer kind actions after review
- Let a detail header's title push its key hints over


### <!-- 10 -->💼 Other
- Allow linker notes, which CI's deny-warnings build fails on


### <!-- 2 -->🚜 Refactor
- Move error content out of title.rs
- Share the Service forward and CronJob calls for kind actions


### <!-- 3 -->📚 Documentation
- Checking rows and acting on them together
- Open a panel again in a new panel
- Connection timeouts and proxies
- The panel tab menu
- Acting on one object of a kind, and Port Forward's new entry points
- Cut the v0.13 documentation snapshot


### <!-- 6 -->🧪 Testing
- Merge patches and scale in the fake cluster; pods harness over any pods
- Bind the bulk actions to function keys in tests


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.12.0



## 0.12.0 - 2026-10-14

### <!-- 0 -->🚀 Features
- Open several Open Logs by Label panels at once


### <!-- 3 -->📚 Documentation
- Several label Logs panels at once
- Cut the v0.12 documentation snapshot


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.11.0



## 0.11.0 - 2026-10-14

### <!-- 0 -->🚀 Features
- Ready and Message columns for kinds that report conditions
- Status message and generic Status section from conditions
- Copy control on the status message
- Open Add Context in its own non-modal window
- Pick the typed label panel's context


### <!-- 1 -->🐛 Bug Fixes
- Keep a long context name's tunnel selector in reach
- Open the typed label panel in the focused list's context


### <!-- 10 -->💼 Other
- Bump shlex from 1.3.0 to 2.0.1


### <!-- 3 -->📚 Documentation
- Ready and Message columns and the status message
- Describe the Add Context window
- Following pods by label, and choosing the label panel's context
- Cut the v0.11 documentation snapshot


### <!-- 6 -->🧪 Testing
- Print field labels, not sections, on failure


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.10.0



## 0.10.0 - 2026-10-13

### <!-- 0 -->🚀 Features
- Write an application log file
- A separate, non-modal Report Issue window
- Show the log before attaching it


### <!-- 10 -->💼 Other
- Add a one-command site check


### <!-- 3 -->📚 Documentation
- Add versioned Jekyll site with app-derived theme
- Add site authoring rules and the docs-ship-with-features rule
- Add the installation page
- Add a guide per capability area
- Add keybinding and MCP tool references
- List every page in the sidebar and on the landing page
- Move README user documentation to the site
- Replace the manual pre-merge steps with the check script
- Fix the build line and document Report… on errors
- Show the README logo on the landing pages
- Document the Report Issue window and the application log
- The log is shown before it is attached
- Cut the v0.10 documentation snapshot
- Snapshot releases on develop before Prepare Release


### <!-- 6 -->🧪 Testing
- Drop the docs content test


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.9.0
- Publish the site to GitHub Pages from master
- Check the site before every build and deploy



## 0.9.0 - 2026-10-12

### <!-- 0 -->🚀 Features
- Show Follow's state and scroll to the newest line on Follow
- Toggle Follow command, bound to s
- Open Logs by Label… in the Window menu
- Colour each pod's tag in a label Logs panel
- Container filter for label Logs panels
- Namespace scope picker for typed label Logs panels


### <!-- 1 -->🐛 Bug Fixes
- Keep a stream's lines when it ends
- Read a terminated container's log to its end
- Go to the end marker, not the line above it
- Stop a quiet log stream once nobody listens
- Resume a re-added label stream instead of replaying its tail
- Copy a tagged line with its pod tag again
- Say when no pod has the filtered container; c resets to All


### <!-- 6 -->🧪 Testing
- Pin the typed label panel's selector-logs behaviour


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.8.0



## 0.8.0 - 2026-10-09

### <!-- 0 -->🚀 Features
- App-local endpoint with token handshake
- Fernrohr mcp stdio adapter
- Context and resource-kind read tools
- List and get resource tools
- Bounded pod logs and result truncation
- Allowlisted cluster actions behind in-app approval
- Panel and saved-layout navigation tools
- In-app agent setup in Settings and the palette
- State icon with tooltip, muted bracketed tunnel
- Default to Name ascending and remember each kind's sort
- Manual tunnel kind in tunnels.toml
- Manual tunnel form in the editor
- A transport can give up, failing its waiters
- Manual tunnels wait for the user's Proceed or Cancel
- Desktop notifications through notify-rust
- A context awaiting confirmation draws attention
- Proceed and Cancel commands for manual tunnels
- Proceed and Cancel in a waiting capsule's menu
- The status line asks to confirm a manual tunnel
- A desktop notification for each manual tunnel prompt
- Bring Fernrohr forward after open_panel and load_layout
- Connect_context tool, approved by the user in the app
- A shared load phase for the list stores
- Show loading, empty and refreshing states


### <!-- 1 -->🐛 Bug Fixes
- Create the endpoint directory owner-only
- Allow the unused Shown variant on Linux release builds
- Readable capsule text in every theme


### <!-- 3 -->📚 Documentation
- Agent access through the MCP server
- Document manual tunnels
- Connect_context and bring-to-front in the agent docs


### <!-- 6 -->🧪 Testing
- Check every section's sidebar title, Agent Access included
- Agent's-eye integration tests through the real adapter
- A manual tunnel's wait holds up no other context
- Manual tunnels end to end
- Give the status-line tests their own contexts
- Connect_context through the real adapter


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.7.0
- Deny warnings in the CI build, as packaging does



## 0.7.0 - 2026-10-08

### <!-- 0 -->🚀 Features
- Saved-layout file store and list-panel view state
- Save Panel Layout command and naming dialog
- Saved Layouts picker with rename and delete
- Load a saved layout with Replace or Add
- Restore a panel for an unheld context as a placeholder
- Layouts section to list and remove saved layouts
- Window-menu entries and command checks for saved layouts
- One search for every list panel
- List the pods running on a node in its detail panel


### <!-- 1 -->🐛 Bug Fixes
- Renew an expired OIDC auth-provider id-token before connecting
- Serialize OIDC renewals and verify the discovered issuer
- Read saved layouts off the main thread, not while rendering
- Show that a metadata chip or copy control copied
- Build on Windows with windows-sys 0.61


### <!-- 10 -->💼 Other
- Bump windows-sys from 0.59.0 to 0.61.2
- Bump tokio from 1.53.1 to 1.53.2
- Bump rust-i18n from 4.2.3 to 4.2.4
- Bump base64 from 0.22.1 to 0.23.1


### <!-- 6 -->🧪 Testing
- End-to-end save, reload, Replace and Add round trips


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.6.0



## 0.6.0 - 2026-10-07

### <!-- 0 -->🚀 Features
- Selectable connection failures, with Report… filled in


### <!-- 1 -->🐛 Bug Fixes
- Find exec auth plugins on the login shell's PATH


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.5.0



## 0.5.0 - 2026-10-07

### <!-- 0 -->🚀 Features
- Irreversible confirmations open on Cancel
- Open each pod's logs in its own Logs panel
- Color the restart count by how alarming it is
- Parse, extract and match label selectors
- Follow the logs of a deployment's pods, or of typed labels
- Copy a label or annotation by clicking its chip
- Select and copy the YAML view's text
- File Report Issue with the GitHub CLI when it's ready
- Show an HPA's replicas and metrics in its list and detail
- Open an Ingress's hosts in the browser
- Colour-code statuses for kinds other than Pods
- Read the system accent colour on Linux and Windows


### <!-- 1 -->🐛 Bug Fixes
- A pod that ran to completion isn't shown not-ready
- Cmd-W's window close checks for unsaved edits
- Log lines can be drag-selected and copied
- Scrolling back stops the Logs panel following
- Case list tab titles like the kind they list
- Open a followed namespace's detail, not its pods
- Key label streams by pod uid, and read a Service's selector by kind
- Confirm before closing one panel that would lose a shell or edit
- Never read the portal in a test build
- Allow the portal's in-flight flag to go unread in a test build


### <!-- 2 -->🚜 Refactor
- Move NavTarget's naming into its own module


### <!-- 6 -->🧪 Testing
- A pod's own Logs panel restores through register_restore
- Press the irreversible key, not cmd-backspace, off macOS


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.4.0



## 0.4.0 - 2026-10-06

### <!-- 0 -->🚀 Features
- Delete a pod with confirmation, or kill it at once
- Edit a resource's YAML and save it as an apply
- Shell into a pod's running container from the Pods panel
- Port-forward a pod or service from its row
- Toggle a container's previous logs
- Jump to a namespace by its position
- A key hints overlay on `?`
- Find the group beside another from the pane tree
- Split the focused group from the keyboard
- Move the focused panel into the group beside it
- Close the focused group, asking once for what would be lost
- Merge the focused group into the one beside it
- Register View Logs on l
- Open the pod's logs from its detail panel
- Show the View Logs key in the header
- List the keys that complete a pending chord
- Show a pending chord and the keys that complete it
- An adjustable Shortcut timeout for ambiguous chords
- Add command tunnels to the tunnel schema
- Run and supervise a command tunnel's command
- Route contexts through command tunnels
- Edit, test and list command tunnels
- Open a panel in the background
- Open a row in the background
- Follow a link in the background
- An Appearance section with Text Size and the theme
- Edit YAML from any list row and a pod's detail panel
- A checked-in desktop entry and the deb's real dependencies
- Build an rpm beside the deb and AppImage
- Package Linux on arm64 too
- Publish SHA256SUMS and document installing on Linux
- Install hicolor icon sizes
- One confirmation dialog with styled names and key hints
- Ctrl-d deletes the selected object
- Ctrl-d deletes the shown object
- Delete, kill, shell and port-forward the panel's pod
- Offer Edit only for kinds the server lets a client patch
- The refusal banner's Dismiss is an icon button with a tooltip
- Look up an object's port-forwards
- Show forwards on Pods and Services rows
- Divide Manage Tunnels and confirm a forward's stop
- Show and control forwards in the pod detail panel
- Stop a port-forward from the keyboard
- A real terminal for pod shells
- Edit a tunnel in a scrollable modal dialog


### <!-- 1 -->🐛 Bug Fixes
- Bind panel keys outside text fields
- Warn when a key starts another command's chord
- List Shell and Port forward in the hint row, and test s / shift-f in a real window
- Keep the chord popover inside the window
- A key that also starts chords waits for the Shortcut timeout
- Cmd-W closes an empty window without a re-entrancy panic
- Kill a stopping command's leader on every platform
- Move and merge default to cmd-k chords, clear of window managers
- Wrap a long conflict prompt inside the window
- A delete's outcome never reports inside the send
- Offer commands of every context on the focus path
- No Delete under an open edit; pod detail gates on the verb
- A keymap.toml override beats another command's default key
- A fetch landing after the delete keeps it deleted
- Name the Service in stop confirmations, align Enter with the button
- Bound the wait for a shell's exit, and show refused input
- Pin gpui-terminal v0.2.1 so shell lines aren't squished
- Sidebar buttons fill the sidebar with whole, left-aligned titles


### <!-- 2 -->🚜 Refactor
- Pass close_window to defer directly
- Reusable delete flow and the discovered delete verb
- Ask to stop a forward through the shared confirmation


### <!-- 3 -->📚 Documentation
- The keyboard, two-step shortcuts and the Shortcut timeout


### <!-- 6 -->🧪 Testing
- Pin every k9s command in the keymap, palette and editor
- Check the keybindings editor lists every arrange command
- Check View Logs' l clashes with no registered key
- Compare the pending cmd-k as the platform writes it
- Confirm a delete by keyboard, not a click
- A focus change mid-extension cancels the wait
- Draw dialogs without their slide-in so clicks land
- Start every test app with motion reduced


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Merge master into develop after v0.3.0
- Retrigger



## 0.3.0 - 2026-10-03

### <!-- 0 -->🚀 Features
- Merge the context bar into the status bar as capsules
- Theme switcher in the status bar
- A gpui-kit toolbar with the app icon and name as the top bar
- Group the Context and View menus; keep Navigate global-only
- Poll kinds that can't be watched; say when a kind can't be listed
- Give an Event its own section
- Browse a context's events, live, filtered and searchable
- Live Events tab from a per-pod event watch
- A time window on the Events tab
- Surface recent warnings on the Overview tab
- Managed fields as keyboard-reachable disclosure rows
- A YAML view that scrolls and folds, in both detail panels
- Copy the resource name and copyable values
- Shorten large label and annotation values to a preview
- Copy a shortened metadata value from the keyboard
- A per-context default namespace for new lists
- Warp every list in a context to the selected pod's namespace
- Filterable, keyboard-operable namespace picker
- Follow the pod live through the shared Pods watch
- Follow the object live through its kind's shared watch
- Follow deletion live - Terminating, deleted, replaced
- Named namespace sets in namespace-sets.toml
- Named namespace sets: switch, apply to context, create, edit, remove
- Quick look popover and row context menu
- Quick look reports deletion in the detail panels' words


### <!-- 1 -->🐛 Bug Fixes
- Let the status bar's capsules scroll when they overflow
- Ship the full icon catalog so the theme switcher draws
- Discover API groups one by one, and let the user refresh
- Refresh link-following's discovery with the Resource panel's
- Restore unreadable saved panels as placeholders, not panics
- Show init containers' own state; colour states by severity
- Enter in the namespace list toggles the keyboard's row, not the hovered one
- Leave Up/Down to whatever has focus inside a list panel
- Keep the quick look's values inside it and pair its footer keys


### <!-- 2 -->🚜 Refactor
- Move the Pods table's column model into its own module


### <!-- 6 -->🧪 Testing
- Confirm Disconnect from the keyboard in the capsule tests
- Select the set name with the platform's Select All
- Give shell tests scratch paths no earlier run can have left a file at
- Move every test's private temp-path helper onto util::test_paths
- Space opens the pod quick look in the real window


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Install GUI dev packages on the release runner
- Merge master into develop after v0.2.0



## 0.2.0 - 2026-10-02

### <!-- 0 -->🚀 Features
- Add Service, Ingress, Endpoints and NetworkPolicy sections
- Add PersistentVolume and StorageClass sections
- Add CronJob and Namespace sections
- Add Role, ClusterRole and binding sections
- Watch any discovered kind into a shared object table
- Add ObjectListPanel, a live list of any discovered kind
- Open every non-Pod kind as a list panel
- Open a list row's object, focusing it if already open
- Save and restore list panels with their column layout
- Add the per-kind column model and cell sorting
- Add workload list columns
- Add config and network list columns
- Add storage, cluster and access-control list columns
- Open the Resource panel on a stored preferred edge
- Ring the focused panel in the accent colour
- Title custom resource lists by kind, group in the tab tooltip
- Describe/YAML keys and first-row Up/Down on list panels
- Close the panel each close control belongs to, the last one too
- Stay connected when the last panel closes; close beside the title
- Fit table columns to their contents; widen the Pods Name column


### <!-- 1 -->🐛 Bug Fixes
- Grant id-token:write so the release workflow can start
- Port report_issue dialog to gpui-kit 0.7's WindowExt API
- Skip fontconfig pkg-config lookup during release Test step
- Let the Resource panel move, collapse and show its focus
- Keep focus on a panel when the focused tab closes
- Focus the displayed panel when a window enters its workspace
- Focus a panel when its displayed tab is clicked
- Drop the panel focus ring; the tab title marks focus
- Keep the Resource panel's header focus bar
- Save a nested split's sizes as drawn, not as first created
- Bring the app and its first window to the front at launch
- Keep Tab inside the focused panel
- Every close of the focused panel leaves a panel focused
- Open new panels in the tab group that last had focus
- Keep a tab strip on lone groups so tabs can be dropped on them


### <!-- 2 -->🚜 Refactor
- Share the watch stream and key session watches by kind
- Drop the list watch's UNWIRED markers


### <!-- 3 -->📚 Documentation
- Name the real pause-info caller in watch_registry


### <!-- 6 -->🧪 Testing
- Drop redundant closures clippy flags
- Check every listed kind gets sections
- Pass register_handler to cx.update directly
- Build the nested split by moving panels, not split_at


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Report issue dialog
## 0.1.0 - 2026-10-02

### <!-- 0 -->🚀 Features
- Cargo workspace, gpui-kit dock shell, kube-rs/tokio deps, CI matrix
- Platform paths and typed TOML config loading
- Tokio runtime spine with coalescing drain and resource index
- Cluster connection - kubeconfig loading, connect probe, API discovery
- App shell - docked multi-panel windows, new window command, workspace persistence
- Resource browser - refcounted watch registry, Pods table with namespace/filter/sort, reconnect reconciliation
- Pod logs - line-by-line stream, follow mode, container selection, distinct terminal states
- Command system - CommandRegistry, keymap.toml loader, fuzzy palette items
- Wire command palette to cmd-shift-p, opening as a Dialog on the focused window
- Wire Pods panel to a live cluster connection and kube_runtime watch
- Wire a real Logs panel into the dock, replacing PlaceholderPanel
- Add keyring dependency with keychain smoke test
- Verify TLS server-name pinning through a local port
- Document ssh on PATH and add a fail-fast check
- Add ManagedForward trait and local-port allocator
- Add the per-forward supervisor task
- Add identity-keyed ForwardRegistry
- Implement SshTunnel transport for section 3.1
- Readiness probe and auth/bind failure classification for SshTunnel
- Section 3.3 jump-host chain test coverage
- Process-group kill on drop and stale-pidfile sweep (section 3.4)
- Implement PodPortForwardTransport and accept-loop bridge (section 4.1)
- Define tunnels.toml schema (section 5.1)
- Add keychain wrapper with in-memory fallback (section 5.2)
- Implement tunnel CRUD store (section 5.3)
- Add context binding to TunnelStore (section 6.1)
- Wire connect path to tunnel forwards (section 6.2)
- Add Paused state to WatchRegistry (section 7.1)
- Implement ConnectionHealth pause/resume on forward flap (section 7.2)
- Wire exec-plugin 401 handling into pause/resume path (section 7.3)
- Surface pause reason and elapsed time on panels (section 7.4)
- Add cluster picker and connect-by-context
- Resource-kind navigation and picker-on-empty-dock
- Wire theme/appearance and redesign picker and sidebar
- Panel navigation and resource kind panels (sections 8-9)
- Scope struct and title-bar rules for resource panels
- Title bar naming kind, cluster, and namespace (section 10)
- Show the Fernrohr logo above the cluster chooser
- Add resource cluster dropdown
- Add cluster namespace selection
- Show the Fernrohr logo at full size in the cluster picker
- Restore context dock layouts
- Show pod detail in its own dockable panel
- `y` opens the pod detail panel on the YAML, not the field list
- Show pod/container in the title, virtualize line rendering
- Sortable, resizable, reorderable Pods table
- Per-context health and severity
- Window status bar
- Bastion-only tunnel config with auth marker
- Derive forward target from the context's API server
- Pick a context's tunnel from the picker
- Tunnels window
- Hold/release a context per window, not per app
- Persist and restore every context a window used
- Native application menu bar, Manrope/Monaco fonts
- Wire per-context release for Disconnect, add window-context-bar's pure decision logic
- Make the Resource panel's cluster dropdown follow the active context
- Add the workspace window's context bar
- Wire the context bar, add/disconnect a context, and persist live contexts
- Name a panel's context in a tooltip and a Context line, not its title
- Resizable Resource panel with the context selector beside its label
- Remember each window's Resource panel width
- Name the context in Logs and Pod detail titles in multi-context windows
- Pod and pod/container headings, with context, at the top of Pod detail and Logs
- Select a context before connecting it
- Drive the cluster picker fully from the keyboard
- Reorganize pod detail panel into tabs
- Register pod detail shortcuts as context-gated commands
- Add the Resource panel's category model
- Group the Resource panel into collapsible category sections
- Add a bottom-pinned filter to the Resource panel
- Make the Resource panel fully keyboard-operable
- Focus Resources command, the keyboard's way into the Resource panel
- Resource panel actions are palette commands
- Resource rows show the kind; the API group moves to a tooltip
- Register the Pods panel shortcuts as palette commands
- Underline the focused panel's tab
- Mark the focused tab with the user's macOS accent colour
- Move keyboard focus between panels, and focus opened panels
- Project the objects a pod references as typed ObjectRefs
- Render followable references as links
- Open followed references in the source panel's context
- Follow references from the keyboard with a "Go to…" picker
- Open any discovered kind in a generic object viewer
- Kind-specific sections for the kinds pods reference
- Switch tabs from the keyboard; Cmd-W closes the focused tab
- In-app keybindings editor
- Configuration tab with per-value Secret reveal
- Reveal a Secret's values one at a time
- Visual definition - one accent, layered surfaces, status colour
- Add release and package workflows
- Replace the About window placeholder with a real one
- Bucket Custom Resources' kinds by API group
- Per-window collapsed-subgroup state, starting empty
- Render Custom Resources' API-group subgroups
- Toggle a subgroup by clicking its header
- A filter opens collapsed subgroups with a match
- Step the Resource panel's keyboard cursor through subgroup headers
- Add a toggle-group command for Custom Resources subgroups
- Start Custom Resources subgroups collapsed
- Add collapse-all and expand-all commands for resource groups
- Collapse large ConfigMap values in the Configuration tab
- Compute each container's expanded detail
- Expand a container card to show its detail
- Use a disclosure chevron and tint secret reveals danger
- Add title_for, a window's title from its mode
- Give each main window a visible initial title
- Re-title a window as its cluster contexts change
- Ad-hoc sign the macOS app and dmg
- Bundle Adamina and add frame, data and code type roles
- Draw frame text in Adamina and data text in Manrope
- Add ui::space spacing tokens scaled by text size
- Add a text-size preference that scales every window
- Add Increase, Decrease and Reset Text Size commands
- Add a Text Size stepper to the Settings window
- Add Report Issue menu item to Help menu (#67)
- Vendor the Kubernetes icon set and its fallbacks
- Look up a resource kind's icon by group and kind
- Draw a kind icon 1:1 at its text's size
- Lead every panel's tab with its kind's icon
- Lead the Resource panel's kind rows with their icons
- Lead every resource reference with its kind's icon
- Show the container icon on each container card
- Credit the Kubernetes icon set and ship its licence
- Lead detail panel headers with a header-size kind icon


### <!-- 1 -->🐛 Bug Fixes
- Allow parking in runtime tests for cross-thread tokio wakeups
- Return the log stream drain Task instead of detaching, fixing a CI race
- Wire ClusterSession into Pods panel creation for a real shared watch
- Capture window geometry on close so quit-and-relaunch actually restores layout
- Correct test.yml path filters after develop/master reconcile
- Silence dead-code noise the cherry-pick missed
- Correct test.yml path filters after develop/master reconcile
- Start dbus/gnome-keyring so Linux tests don't hang on Secret Service
- Stop two suites depending on ambient machine state
- Floor the window size so the picker cannot be clipped
- Ship the logo losslessly - the q90 encode degraded at display size
- Drop mono font in Pods table, inset focus border, fix list panel titles
- Move namespace picker into panel bodies, expand pod detail
- Bind the panel's own shortcuts, fix focus-loss border
- Double-click opens pod detail, container picker, follow/jump controls, YAML toggle relocation
- Keep the selected pod highlighted across sorts and row updates
- Don't flag bindings stale when the kubeconfig can't be read
- Refresh open pickers when tunnels change
- Remove the inset border around panel content
- Report the full error source chain on connect failures
- Restore stale temp-file cleanup dropped from the WIP commit
- Put tunnel commands in the native menu bar's Context menu
- Defer context sync to stop re-entrant updates; cover the context bar
- Draw Root's dialog, sheet and notification layers in main windows
- Capsule context chips and give the disconnect dialog its buttons
- Right-align the Resource panel's context selector
- Open the Tunnels window at a modest, centered size
- Keep the Resource panel's context selector inside the panel
- Carry the context with a selected pod
- Readable, copyable stream errors
- Render error text verbatim through markdown
- Draw the Resource panel header outside Sidebar's slot
- Stop ssh forwards when the app quits and sweep leftovers at startup
- Only a click selects a picker context; drop Connect's missing icon
- Standard macOS app and window menu items, with their shortcuts
- Harden pod detail Events and Managed Fields tabs
- Bind every registered command; one key hint per picker action
- Don't restore windows the user closed
- Stop process-group kill from signalling every process on Linux
- Keep the pod heading's context label from overlapping the key hints
- Gate the test-only Resource panel focus query
- Command palette focuses its search and offers the focused panel's commands
- The command palette keeps its own, visible keyboard selection
- Register the platform menu items and drop duplicate bindings
- Adopt #24's focused-tab title and drop focus_frame
- Open a panel in the tab group it was opened from
- Make followable links look like links before hover
- Keep test accessors private; test the rebuilt menu
- Add icns icon and before-packaging-command for cargo-packager
- Put the Expand control beside its ConfigMap key
- Collapse ConfigMap values only past 100 characters
- Save a window's content size, not its outer frame
- Save only main windows' layouts at quit
- Save the workspace when a window stops moving or resizing
- Align container card text and drop the Containers label
- Unset empty Apple secrets before packaging
- Accept the dmg license without a failing pipe
- Bundle Manrope as static faces, not a variable font
- Ship the OFL licence with the bundled fonts
- Restore About window close button and app-name color
- Draw the logo at its device resolution
- Draw the icon at its full size and resolution
- Focus what the picker draws, so the palette opens without a kubeconfig


### <!-- 10 -->💼 Other
- Single-threaded verbose test run with timeout to isolate Linux hang
- Keep debug test wrapper Linux-only, macOS lacks GNU stdbuf/timeout
- Cut Linux debug-info/parallelism and log memory to test OOM theory
- Split Build step per-OS, empty RUSTFLAGS/CARGO_BUILD_JOBS broke macOS
- Drop unproven dbus/debuginfo experiments, keep bounded Linux test run
- Resolve develop conflict
- Per-run keychain ids in store tests, unconditional credential delete
- Bump tokio-tungstenite from 0.29.0 to 0.30.0
- Bump gpui-kit from 0.6.6 to 0.7.0


### <!-- 2 -->🚜 Refactor
- Organize the code
- Drop the per-panel pause banner
- Model a window's contexts as a list
- Split pod_detail.rs into a module under the 500-line limit
- Move panel title tests to a sibling tests.rs
- Move pidfile tests to a sibling tests.rs
- Split util/shell.rs and its tests under the 500-line limit
- Share the keystroke-test window helpers via test_support
- Split pods.rs and its tests under the 500-line limit
- Split connection.rs under the 500-line limit
- Split picker.rs and its tests under the 500-line limit
- Split the tunnels list and editor under the 500-line limit
- Split util/logs.rs under the 500-line limit
- Split session.rs under the 500-line limit
- Split tunnel/store.rs under the 500-line limit
- Split the sshd integration tests under the 500-line limit
- Space detail panels with the spacing tokens
- Space tables with the spacing tokens
- Space the context and status bars with the spacing tokens
- Space dialogs and windows with the spacing tokens
- Open and close dialogs through WindowExt
- Name util::shell::open_window explicitly
- Open every window through gpui_kit::open_window


### <!-- 3 -->📚 Documentation
- Add logo to top of README
- Add logo to top of README
- Add logo to top of README
- Note that keyboard navigation is a first-class requirement
- Every user-facing action is a command palette entry


### <!-- 5 -->🎨 Styling
- Apply cargo fmt
- Format pod detail panel


### <!-- 6 -->🧪 Testing
- Cover target-loss recovery via the existing supervisor (section 4.2)
- Assert unbound context never touches ForwardRegistry
- Close out deferred tests for 1.2, 3.2, 4.4
- Cover context dock layouts
- Cover second-window connect through the real picker path
- Pin the shortcut from a focused child scope, both ways
- Allow parking where tests start a real cluster connect
- Pin registry sessions to a fixed connection state in tests
- Make real-keychain tests opt-in
- Compare bindings through the same parse, not a macOS literal
- Wait for the swept orphan to be reaped
- Check the platform shortcuts on every platform
- Wait for the orphaned stand-in to settle before sweeping it
- Reduce motion so picker clicks don't race the dialog's entrance
- Reduce motion in the object panel's picker tests
- Pin keymap.toml overrides for the panel focus commands
- Compare keys as each platform spells them
- A filter shows only subgroups with a match
- Replace real cluster names with placeholders
- Assert window titles across context changes and restore


### <!-- 7 -->⚙️ Miscellaneous Tasks
- Rename the license file
- Scaffold Rust project with CI, docs, and robot guidance
- Store images
- Add symlink to Rust structure rules
- Silence pre-existing dead-code clippy noise per UNWIRED convention
- Silence pre-existing dead-code clippy noise per UNWIRED convention
- Store images
- Merge master (tunnel-subsystem) into develop
- Checkpoint
- Checkpoint
- Checkpoint
- Ignore worktrees/
- Checkpoint
- Update README with signing instructions


# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Repository scaffolding with CI, testing, and contribution guidelines
- Rust project structure with GPUI and GPUI-Kit dependencies
- Initial GitHub Actions workflows for build and lint checks
