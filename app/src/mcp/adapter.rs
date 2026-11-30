//! `fernrohr mcp`: the stdio MCP server an MCP client launches (design.md:
//! Stdio adapter with local app RPC).
//!
//! `rmcp` handles the protocol - initialization, version negotiation, JSON-RPC
//! framing, cancellation. This module only translates: `tools/list` and
//! `tools/call` become a [`Request`] to the running app through [`AppClient`],
//! and the [`Reply`] becomes an MCP result. It never starts the app; with none
//! running, every request gets a structured `unavailable` error.
//!
//! Tool failures are tool results with `isError` and a structured `error`
//! object, which a client shows its model. Only what MCP calls protocol
//! errors - no tool by that name, or no tool list to give - are JSON-RPC
//! errors, carrying the same object as their `data`.

use super::client::{AppClient, Call};
use super::endpoint::EndpointPaths;
use super::error::ToolError;
use super::protocol::Reply;
use super::tools::{ToolKind, ToolOutput, ToolSpec};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorCode, ErrorData, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use serde_json::{Value, json};
use shutdown::Stop;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

mod shutdown;

/// Runs `fernrohr mcp` on this process's stdin and stdout until the client
/// goes away, and returns the exit code.
pub(super) fn run() -> i32 {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("fernrohr mcp: could not start: {error}");
            return 1;
        }
    };
    // Taken before anything awaits, so a parent that exits during startup still
    // counts as a change.
    let parent = std::os::unix::process::parent_id();
    let client = AppClient::new(EndpointPaths::default_location()).with_client_pid(parent);
    let ended = runtime.block_on(serve(
        client,
        rmcp::transport::stdio(),
        shutdown::client_gone(parent),
    ));
    // Not a plain drop: dropping the runtime waits for its blocking pool, and
    // stdin's reader sits there until someone writes, which may be never.
    runtime.shutdown_background();
    match ended {
        Ok(stop) => stop.exit_code(),
        Err(error) => {
            // stdout is the protocol stream; diagnostics go to stderr, which
            // MCP clients collect as the server's log.
            eprintln!("fernrohr mcp: {error}");
            1
        }
    }
}

/// Serves MCP over `transport` - stdio in production, an in-memory pipe in
/// tests - forwarding to the app behind `client`, until the client closes the
/// transport or `shutdown` resolves first. Shutdown abandons the session,
/// handshake and in-flight requests included: dropping rmcp's running service
/// cancels it.
pub(super) async fn serve<R, W>(
    client: AppClient,
    transport: (R, W),
    shutdown: impl Future<Output = Stop>,
) -> Result<Stop, String>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let session = async {
        let running = Adapter { client }
            .serve(transport)
            .await
            .map_err(|error| error.to_string())?;
        running.waiting().await.map_err(|error| error.to_string())?;
        Ok(Stop::Closed)
    };
    tokio::select! {
        ended = session => ended,
        stop = shutdown => Ok(stop),
    }
}

struct Adapter {
    client: AppClient,
}

impl ServerHandler for Adapter {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("fernrohr", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Reads the Kubernetes clusters connected in the running Fernrohr app and \
                 shows resources in its panels. Fernrohr must be running.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let client_name = client_name(&context);
        match self
            .client
            .request(&Call::ListTools, client_name.as_deref())
            .await
        {
            Ok(Reply::Tools { tools }) => Ok(ListToolsResult::with_all_items(
                tools.into_iter().map(mcp_tool).collect(),
            )),
            Ok(Reply::Refused { error }) => Err(protocol_error(&error)),
            Ok(Reply::Called { .. } | Reply::Session { .. }) => {
                Err(protocol_error(&ToolError::Internal))
            }
            Err(error) => Err(protocol_error(&error)),
        }
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let call = Call::CallTool {
            name: request.name.into_owned(),
            arguments: request.arguments.unwrap_or_default(),
        };
        let client_name = client_name(&context);
        let result = match self.client.request(&call, client_name.as_deref()).await {
            Ok(Reply::Called { result }) => result,
            Ok(Reply::Refused { error }) => Err(error),
            Ok(Reply::Tools { .. } | Reply::Session { .. }) => Err(ToolError::Internal),
            Err(error) => Err(error),
        };
        match result {
            Ok(output) => Ok(CallToolResult::structured(output_json(output)).into()),
            Err(error @ ToolError::UnknownTool { .. }) => Err(ErrorData::invalid_params(
                error.to_string(),
                Some(error.to_json()),
            )),
            Err(error) => {
                Ok(CallToolResult::structured_error(json!({ "error": error.to_json() })).into())
            }
        }
    }
}

/// The name the MCP client reported in `initialize`, if any: self-reported,
/// so the app shows it as a label and never trusts it (`mcp-connections`
/// Security 5).
fn client_name(context: &RequestContext<RoleServer>) -> Option<String> {
    context
        .peer
        .peer_info()
        .map(|info| info.client_info.name.clone())
}

/// A tool as MCP lists it. Its kind becomes the read-only hint; the hint is
/// advice to the client, never the authority - actions are gated in the app.
fn mcp_tool(spec: ToolSpec) -> Tool {
    let annotations = ToolAnnotations::new()
        .read_only(spec.kind != ToolKind::Action)
        .destructive(spec.kind == ToolKind::Action);
    Tool::new(spec.name, spec.description, Arc::new(spec.input_schema))
        .with_title(spec.title)
        .with_annotations(annotations)
}

/// A result's structured content: the tool's object, flagged when the tool
/// cut it short.
fn output_json(output: ToolOutput) -> Value {
    let mut content = output.content;
    if output.truncated {
        content.insert("truncated".to_string(), Value::Bool(true));
    }
    Value::Object(content)
}

fn protocol_error(error: &ToolError) -> ErrorData {
    ErrorData::new(
        ErrorCode::INTERNAL_ERROR,
        error.to_string(),
        Some(error.to_json()),
    )
}

#[cfg(test)]
mod tests;
