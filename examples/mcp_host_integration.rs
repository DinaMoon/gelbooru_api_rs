use std::future::Future;
use std::sync::Arc;

use gelbooru_api_rs::mcp::{
    CallToolResult, ContentBlock, ErrorData, Implementation, ServerConfig, Tool, ToolAnnotations,
};
use gelbooru_api_rs::rmcp::model::{
    CallToolRequestParams, CallToolResponse, JsonObject, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities,
};
use gelbooru_api_rs::rmcp::service::{RequestContext, RoleServer};
use gelbooru_api_rs::rmcp::{ServerHandler, ServiceExt};
use gelbooru_api_rs::{GelbooruClient, GelbooruMcpServer};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Example host application combining its own MCP tools with `gelbooru_api_rs`
/// tools exposed under the `gelbooru_` prefix.
#[derive(Clone)]
struct HostMcpServer {
    /// Built-in Gelbooru MCP server exposing public read-only tools.
    gelbooru: GelbooruMcpServer,
}

impl HostMcpServer {
    /// Creates the combined host application MCP server.
    fn new() -> Self {
        let client = GelbooruClient::default();
        let gelbooru = client
            .mcp_builder()
            .with_tool_prefix("gelbooru_")
            .public_only()
            .allow_mutations(false)
            .build();

        Self { gelbooru }
    }

    /// Returns the host application's own tool definition.
    fn host_ping_tool() -> Tool {
        let schema: JsonObject = serde_json::from_value(json!({
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "Optional message" }
            },
            "additionalProperties": false
        }))
        .unwrap_or_default();

        Tool::new(
            "host_ping",
            "Health check for the host application's own MCP handler.",
            Arc::new(schema),
        )
        .with_title("Host Ping")
        .with_annotations(ToolAnnotations::new().read_only(true).destructive(false))
    }

    /// Collects the combined registry of host and `gelbooru_api_rs` tools.
    fn all_tools(&self) -> Vec<Tool> {
        let mut tools = vec![Self::host_ping_tool()];
        tools.extend(self.gelbooru.tool_definitions());
        tools
    }
}

impl ServerHandler for HostMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("my-booru-app", "1.0.0"))
            .with_instructions(
                "Combined MCP server: `host_ping` for host checks and `gelbooru_*` for Gelbooru search.",
            )
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(self.all_tools())))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        if name == "host_ping" {
            Some(Self::host_ping_tool())
        } else {
            self.gelbooru.find_tool(name)
        }
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.into_owned();
        let args = request
            .arguments
            .map(Value::Object)
            .unwrap_or_else(|| json!({}));

        if name == "host_ping" {
            let echo = args
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("pong");
            let res = CallToolResult::success(vec![ContentBlock::text(
                json!({ "host": "my-booru-app", "reply": echo }).to_string(),
            )]);
            return Ok(CallToolResponse::Complete(res));
        }

        if self.gelbooru.handles_tool(&name) {
            let res = self.gelbooru.call_tool(&name, args).await;
            return Ok(CallToolResponse::Complete(res));
        }

        Err(ErrorData::invalid_params(
            format!("Unknown tool: {name}"),
            None,
        ))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let host = HostMcpServer::new();
    println!(
        "🔌 Registered tools in combined server: {}",
        host.all_tools().len()
    );

    // Run a demo exchange over in-memory duplex channels (no external client required)
    let (client_read, server_write) = tokio::io::duplex(64 * 1024);
    let (server_read, mut client_write) = tokio::io::duplex(64 * 1024);

    let server_task = tokio::spawn(async move {
        let running = host.serve((server_read, server_write)).await?;
        running.waiting().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    });

    let mut reader = BufReader::new(client_read).lines();

    let init_resp = send_recv(
        &mut client_write,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "demo-host-client", "version": "1.0" }
            }
        }),
    )
    .await?;
    println!(
        "🤝 Initialize: server={} v{}",
        init_resp["result"]["serverInfo"]["name"], init_resp["result"]["serverInfo"]["version"]
    );

    client_write
        .write_all(
            format!(
                "{}\n",
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
            )
            .as_bytes(),
        )
        .await?;
    client_write.flush().await?;

    let list_resp = send_recv(
        &mut client_write,
        &mut reader,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
    )
    .await?;
    let tools = list_resp["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    println!("🧰 First tool: {}", tools[0]["name"]);
    println!(
        "📦 Gelbooru tools with 'gelbooru_' prefix: {}",
        tools
            .iter()
            .filter(|t| t["name"].as_str().unwrap_or("").starts_with("gelbooru_"))
            .count()
    );

    let ping_resp = send_recv(
        &mut client_write,
        &mut reader,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "host_ping",
                "arguments": { "message": "hello from host!" }
            }
        }),
    )
    .await?;
    println!(
        "🏓 host_ping reply: {}",
        ping_resp["result"]["content"][0]["text"]
    );

    drop(client_write);
    let _ = server_task.await?;
    Ok(())
}

/// Sends a JSON-RPC message over the stream and reads a single response line.
async fn send_recv(
    writer: &mut tokio::io::DuplexStream,
    reader: &mut tokio::io::Lines<BufReader<tokio::io::DuplexStream>>,
    payload: Value,
) -> Result<Value, Box<dyn std::error::Error>> {
    writer
        .write_all(format!("{payload}\n").as_bytes())
        .await?;
    writer.flush().await?;
    let line = reader.next_line().await?.unwrap_or_default();
    Ok(serde_json::from_str(&line)?)
}
