---
title: Work with coding agents
version: latest
---

# Work with coding agents

Fernrohr is an [MCP](https://modelcontextprotocol.io) server, so a coding agent such as Claude Code can use the clusters you have open in the app. The agent works through Fernrohr's own connections, tunnels and permissions. It never sees your kubeconfig, credentials or tunnel secrets, and it can only reach a context that a Fernrohr window has open, or one you let it connect.

Fernrohr has to be running for the agent to get an answer. It doesn't start the app on the agent's behalf. If the app isn't running, the agent gets an "unavailable" error and no window opens.

## Set up an agent

Open Settings and go to Agent Access. It shows a ready-to-run command for Claude Code, Codex, Gemini CLI and OpenCode, each with a copy button. From the keyboard, press <kbd>⌘⇧P</kbd> to open the command palette, run **Copy MCP Setup Command** and pick the agent.

Each command registers Fernrohr for your user, so it works in every project. It runs this installation's `fernrohr mcp` by its full path:

```sh
claude mcp add --scope user fernrohr -- '/path/to/fernrohr' mcp
codex mcp add fernrohr -- '/path/to/fernrohr' mcp
gemini mcp add --scope user fernrohr '/path/to/fernrohr' mcp
opencode mcp add fernrohr --global -- '/path/to/fernrohr' mcp
```

Older OpenCode releases lack `mcp add`, so the section also offers a config entry to paste into `opencode.json`. Put it under `mcp.fernrohr` in OpenCode 1.x, or under `mcp.servers.fernrohr` in 2.x:

```json
{
  "type": "local",
  "command": ["/path/to/fernrohr", "mcp"]
}
```

Copy the command from the running app rather than typing it, because the path in it is the one the app is running from. If that path won't last, the section explains why instead of offering a command:

- On macOS, an app opened straight from Downloads or a disk image runs from a temporary copy. Move Fernrohr to Applications and open it from there.
- A development build runs from Cargo's `target` directory, which the next build or `cargo clean` replaces. Install Fernrohr and open the installed app.

The connection between `fernrohr mcp` and the app is a Unix-domain socket in your per-user runtime directory, readable only by you and checked against a token that changes every launch. It is never a network port. Windows has no agent access yet, and the section says so.

To see what the command does, ask it for help. Neither of these opens the app or touches a running one:

```sh
'/path/to/fernrohr' --help
'/path/to/fernrohr' mcp --help
```

`fernrohr mcp` ends when the agent's client closes it, stops it, or exits, so it doesn't stay running after the agent session. Any argument Fernrohr doesn't recognize prints an error and the usage instead of starting the app.

## What an agent can do

An agent can only use clusters open in your windows, or ones you approved it to connect, through the same sessions the app uses. A cluster another agent connected stays hidden from it until you approve it for that agent too. It never gets Kubernetes credentials, kubeconfig contents, authorization headers or tunnel secrets, and error messages are cleaned of them.

- **Read.** List contexts and whether each is connected, list a context's resource kinds, list and get resources, and read a pod's logs. Secret values come back as their sizes, never their contents. Large results are cut short and say so.
- **Navigate.** Open or focus a resource list or an object's detail panel in the window holding its context (a context only the agent connected joins a window first, after you approve it), list your saved layouts, and load one in Add or Replace mode. A layout panel for a context the window isn't connected to comes back as a placeholder, and loading a layout never connects a context. Opening a panel or loading a layout brings Fernrohr to the front with that window focused, so you see what the agent is showing you. Reads and listing layouts never take focus.
- **Connect.** Connect a context from your kubeconfig, only with your approval. The connection belongs to that agent: no window opens for it, and closing your windows doesn't cut the agent off. The agent is told within 20 seconds whether the context connected, is waiting for its tunnel, is waiting for you to confirm a manual tunnel, or failed. Otherwise it is told the context is still connecting. A context one of your windows already has needs no approval, and that window comes to the front if it's the frontmost one. The agent's hold on it then outlasts the window. When you close the last window holding a context an agent also holds, Fernrohr asks first. **Close Window** (<kbd>Enter</kbd>) closes it and leaves the agent connected. **Close and End Agent's Hold** (<kbd>⌘↵</kbd>, <kbd>Ctrl</kbd><kbd>Enter</kbd> off macOS) also ends the agent's hold, so the context disconnects. You can end it later from the Connections window.
- **Act**, only with your approval, on this fixed list: set or remove one ConfigMap key, scale a Deployment, StatefulSet or ReplicaSet, restart or roll back a Deployment, StatefulSet or DaemonSet, pause or resume a Deployment's rollout, delete 1 to 10 named Pods, trigger a Job from a CronJob, and suspend or resume a CronJob.

The agent can't create, edit, patch or delete anything else, can't edit resource YAML or call raw Kubernetes API paths, and can't write Secrets. A request outside the list, such as scaling a DaemonSet or deleting 11 Pods in one call, is rejected without asking you.

The [MCP tools reference]({{ '/latest/reference/mcp-tools/' | relative_url }}) lists every tool with its parameters and results.

## Approve actions and connections

Every action opens a confirmation in Fernrohr. It names the action, context, namespace, kind and every object the action touches, with the values it changes, such as the replica count before and after, a ConfigMap key's old and new value, or the revision a rollback returns to. To show those, the action reads the objects first. Nothing is written until you allow it.

- Rolling back and deleting Pods can't be undone, so their confirmation opens on Cancel and <kbd>Enter</kbd> cancels. Allow them by clicking the button, by tabbing to it, or with <kbd>⌘⌫</kbd> (<kbd>Ctrl</kbd><kbd>Backspace</kbd> off macOS). Other actions can be allowed with <kbd>Enter</kbd>.
- A request opens when the agent sends it, in the front Fernrohr window, which comes forward. Fernrohr doesn't take keyboard focus from the app you're using, so click the window or switch to Fernrohr to answer it. That first click only brings the window forward; see [Windows]({{ '/latest/windows-panels/' | relative_url }}). If you were in another app when it arrived, Fernrohr also posts a desktop notification, and clicking it focuses the window asking. See [Desktop notifications]({{ '/latest/settings/' | relative_url }}#desktop-notifications).
- A request can't be allowed until you've had it in front of you for half a second, with its window active and its dialog focused. Until then, the allow buttons and their keys (<kbd>Enter</kbd>, <kbd>Space</kbd>, <kbd>⌘⌫</kbd> and <kbd>⌘↵</kbd>) do nothing, so a key you were already pressing, or a click meant for another window, can't answer it. A key you pressed too early has to be let go before any of those keys counts, so a key you're holding down never allows a request. In the same way, a click that you start too early doesn't count, even if you let go of the button later: click again. <kbd>Esc</kbd> and **Cancel** work straight away. Clicking outside the request does nothing.
- <kbd>Esc</kbd> denies. A request you don't answer within 2 minutes is denied, and its dialog closes. It also closes if the agent stops waiting.
- The agent is told whether you allowed the action, denied it, or it timed out. A denied or timed-out action sends nothing to the cluster.
- Requests are asked one at a time. A second waits until you answer the first.

Connecting a context asks too. The prompt names the context and the tunnel it is bound to, with the tunnel's kind, and says the agent will be able to read it. Connecting changes nothing in the cluster and disconnecting undoes it, so <kbd>Enter</kbd> allows it. A denied or unanswered request connects nothing and starts no tunnel or sign-in.

The prompt offers two ways to allow a connection:

- **Allow for this session** (<kbd>Enter</kbd>, the default) lets only the asking session use the connection. Another session asks again, even one from the same agent, and the connection closes about 30 seconds after the session ends.
- **Allow until this client exits** (<kbd>⌘↵</kbd>, <kbd>Ctrl</kbd><kbd>Enter</kbd> off macOS) lets every session the same MCP client starts use the connection without asking, with no time limit: it ends when that client exits or when you end it in the [Connections window]({{ '/latest/clusters/' | relative_url }}#see-every-connection), which shows how long it has been held. It suits a client or gateway that starts Fernrohr's MCP server anew for every request, such as `supergateway` serving it over HTTP: with **Allow for this session**, each of its requests would be a new session and would ask again. Everything behind one gateway counts as one client. Fernrohr offers this choice only when it can tell which process started the agent's MCP server, and the question names that process and its process ID in its **Client** row. The name is the one the process gives itself. An MCP server whose own launcher has exited, and which `init`, `launchd` or `systemd` has adopted, has no client, so the choice isn't offered.

When the client already started more than one session, the prompt warns you that it may start one for every request, as a gateway that starts the MCP server anew for every request does. If it does, **Allow for this session** ends the connection as soon as the agent's request returns, so the agent's next request finds the context disconnected. A client that only restarted its MCP server once looks the same, which is why the warning says "may". The warning describes both choices without recommending either, and names the key for **Allow until this client exits**, <kbd>⌘↵</kbd> (<kbd>Ctrl</kbd><kbd>Enter</kbd> off macOS), which keeps the connection for the agent's later requests with no time limit. <kbd>Enter</kbd> still chooses **Allow for this session**.

Showing a context in a window asks too, when only the asking agent has it connected. The prompt
says that once a window shows it, every agent can use it without asking you. <kbd>Enter</kbd> allows it.

You approve each agent separately. Another agent's approval never counts, and an agent that restarts asks again. When an agent exits, its connections close about 30 seconds later, unless one of your windows uses them too. A connection you allowed until the client exits stays open for as long as that client keeps running, however long it goes between requests, and only that client's sessions can use it. About 30 seconds after the client exits, it closes. To end it sooner, use **End agent's hold** or **Disconnect** in the [Connections window]({{ '/latest/clusters/' | relative_url }}#see-every-connection). Its client's next session then asks again. Everything behind one gateway counts as one client, so such a connection lasts as long as the gateway runs. If an agent reports that its session with Fernrohr has ended, restart the agent's MCP client.

Reads and navigation need no approval.

## When no window is open

On macOS, Fernrohr keeps running in the menu bar after you close its last window (see
[Quiet mode]({{ '/latest/windows-panels/' | relative_url }}#quiet-mode)). Closing the last window
disconnects every cluster only your windows held. A connection an agent holds stays open, with its
tunnel, so the agent's reads keep working without reconnecting or asking again. Any other context
reads as not connected until a window or an agent connects it.

An agent request that needs a window brings one back: a window opens where you closed the last one,
Fernrohr comes to the front, and the request shows there. That covers approvals for actions and
connections, opening a panel, and loading a layout. The window doesn't bring back the contexts you
closed, so nothing reconnects unless you approve it, and cancelling an approval leaves every context
as it was. To get your last window back with its contexts, click the Dock icon instead.

**Keep the MCP server running in the background**, in Settings > Agent Access, is on by default.
Turn it off and the MCP server stops when the last window closes, then starts again with the next
window. Stopping it ends every agent's session, so the connections agents held close too. The palette offers the same choice as **Keep the MCP Server Running in the Background** and
**Stop the MCP Server When the Last Window Closes**. On Linux, Fernrohr quits with its last window,
and the MCP server stops with it.

*Summarizes the capability specs: `agent-mcp`.*
