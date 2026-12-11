//! Constants for the agent MCP endpoint and its approvals: limits, timeouts and
//! queue sizes. Re-exported from `consts`.

use std::time::Duration;

/// `agent-mcp`: the largest frame the app's MCP endpoint reads from the
/// `fernrohr mcp` adapter - a handshake or one tool call's arguments. Typed tool
/// inputs are names and small values, so this is generous, and it stops a
/// client from making the app buffer an arbitrary body.
pub(crate) const MCP_MAX_REQUEST_BYTES: usize = 1024 * 1024;

/// `agent-mcp`: the largest reply the endpoint sends - a tool list, or one tool
/// result after its own truncation. A result past this is replaced by a
/// too-large error rather than sent (design.md Risks: large responses).
pub(crate) const MCP_MAX_REPLY_BYTES: usize = 8 * 1024 * 1024;

/// `agent-mcp`: how long a new endpoint connection has to complete its
/// handshake, and then to send its request, before the app drops it, so a
/// client that connects and says nothing doesn't hold a connection slot.
pub(crate) const MCP_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// `agent-mcp`: how many endpoint connections are served at once. Each tool
/// call is its own connection, and a call awaiting user approval holds one,
/// so this bounds the work a misbehaving client can queue up.
pub(crate) const MCP_MAX_CONNECTIONS: usize = 16;

/// `mcp-connections`: how many MCP sessions (one per running `fernrohr mcp`,
/// so one per MCP client) the app keeps open at once. A session holds its
/// socket for the client's whole life, so sessions get their own budget rather
/// than taking request slots.
pub(crate) const MCP_MAX_SESSIONS: usize = 8;

/// Security pass 2, S12: how many of [`MCP_MAX_SESSIONS`] one launching client
/// may hold, so one local process can't take them all and lock other clients
/// out. Sessions whose launcher is unknown share this budget.
pub(crate) const MCP_MAX_SESSIONS_PER_CLIENT: usize = 4;

/// `mcp-connections` design decision 3: how long an ended MCP session's
/// connections stay open, ownerless, before they're released. Only delays the
/// disconnect - nothing can claim them meanwhile (Security 2), unless the
/// session's client still runs ([`MCP_CLIENT_IDLE_LINGER`]).
pub(crate) const MCP_SESSION_GRACE: Duration = Duration::from_secs(30);

/// App#490: how long an ended MCP session's connections stay open while the
/// process that launched its adapter still runs, for that client's next
/// session to take back. A client behind a gateway that starts an adapter per
/// request ends a session after every call, so this is how long it may sit
/// idle between calls before a context it connected closes.
pub(crate) const MCP_CLIENT_IDLE_LINGER: Duration = Duration::from_secs(15 * 60);

/// `agent-mcp`: how many objects `list_resources` returns in one page when
/// the client doesn't say, and the most it may ask for - a page, not a whole
/// cluster, so one call can't pull every object of a big kind at once.
pub(crate) const MCP_LIST_DEFAULT_LIMIT: u32 = 100;
pub(crate) const MCP_LIST_MAX_LIMIT: u32 = 500;

/// `agent-mcp`: the most a read tool puts in one result - a page of objects
/// or a pod's logs. Well under [`MCP_MAX_REPLY_BYTES`]; a list page past it
/// is cut short and says so, a single object past it is refused.
pub(crate) const MCP_RESULT_BUDGET_BYTES: usize = 1024 * 1024;

/// `agent-mcp`: `get_pod_logs`' line window - how many of the newest lines it
/// asks for when the client doesn't say, and the most it may ask for.
pub(crate) const MCP_LOG_DEFAULT_TAIL_LINES: i64 = 200;
pub(crate) const MCP_LOG_MAX_TAIL_LINES: i64 = 5000;

/// `agent-mcp`: how many bytes of logs `get_pod_logs` returns when the client
/// doesn't say. At most [`MCP_RESULT_BUDGET_BYTES`].
pub(crate) const MCP_LOG_DEFAULT_BYTES: usize = 256 * 1024;

/// `agent-mcp`: the most log bytes read from the cluster for one call, before
/// the newest are kept: the line window can hold very long lines, and the app
/// must not buffer them without bound.
pub(crate) const MCP_LOG_READ_CAP: usize = 8 * 1024 * 1024;

/// `agent-mcp`: how long an action tool waits for the user to allow or deny
/// it in the app before it gives up, sending nothing. Long enough to switch to
/// the app and read the dialog; short enough that an agent left waiting hears
/// back.
pub(crate) const MCP_APPROVAL_TIMEOUT: Duration = Duration::from_secs(120);

/// `agent-mcp`'s `connect_context`: how long it waits for an approved
/// connection to settle before reporting it as still connecting
/// (`mcp-connect-and-focus` D3). The connection carries on after.
pub(crate) const MCP_CONNECT_SETTLE: Duration = Duration::from_secs(20);

/// How often `connect_context` looks at a connection while it settles.
pub(crate) const MCP_CONNECT_POLL: Duration = Duration::from_millis(100);

/// `fernrohr mcp`: how often the adapter checks whether the process that
/// launched it has exited, so it stops with a client that died without closing
/// its stdin (`cli-help-and-shutdown` D3).
pub(crate) const MCP_PARENT_POLL: Duration = Duration::from_secs(1);

/// `key-hint-rows` D1: the most lines a panel's key-hint row wraps onto before
/// it collapses to its essential hints and an overflow control.
pub(crate) const MAX_HINT_LINES: usize = 3;

/// `agent-mcp`: the most Pods one `delete_pods` call may name (design.md).
pub(crate) const MCP_DELETE_PODS_MAX: usize = 10;

/// Security pass 2, S1: how long an agent's approval dialog ignores its
/// confirm keys after it opens. It takes focus when it appears, so an Enter
/// or Space the user was already typing elsewhere would otherwise answer it.
/// Long enough to outlast a keystroke in flight, short enough not to be felt.
pub(crate) const APPROVAL_ARMING_DELAY: Duration = Duration::from_millis(500);

/// Security pass 2, S6: the largest value `set_configmap_value` sets. The
/// approval dialog shows a new value whole, so the user approves all of it;
/// past this it couldn't be read there, so it is refused rather than cut.
pub(crate) const MCP_CONFIGMAP_VALUE_MAX_BYTES: usize = 16 * 1024;

/// `agent-mcp`: how many foreground jobs - tool work that needs GPUI state -
/// may wait for the main thread at once before the tool handlers queueing
/// them wait too.
pub(crate) const MCP_FOREGROUND_QUEUE: usize = 32;
