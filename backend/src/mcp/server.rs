use std::net::{Ipv4Addr, SocketAddr};

use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use tokio_util::sync::CancellationToken;

use super::{tools::ObdMcp, McpContext};

/// A running MCP server. Dropping it does not stop the server; call
/// [`RunningServer::stop`].
pub struct RunningServer {
    addr: SocketAddr,
    shutdown: CancellationToken,
}

impl RunningServer {
    /// The URL an MCP client should be pointed at.
    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// Closes every agent session and stops listening.
    pub fn stop(self) {
        self.shutdown.cancel();
    }
}

/// Starts serving MCP over streamable HTTP on `127.0.0.1:port`.
///
/// Pass port `0` to let the OS pick a free one. Must be called from inside a
/// Tokio runtime.
///
/// The server only listens on loopback, only answers requests addressed to a
/// loopback host, and rejects any request carrying an `Origin` header, so a
/// web page open in the user's browser cannot drive the vehicle connection.
pub async fn start(port: u16, context: McpContext) -> std::io::Result<RunningServer> {
    let shutdown = CancellationToken::new();

    let service: StreamableHttpService<ObdMcp, LocalSessionManager> = StreamableHttpService::new(
        move || Ok(ObdMcp::new(context.clone())),
        Default::default(),
        StreamableHttpServerConfig::default()
            .enforce_origin_validation()
            .with_cancellation_token(shutdown.child_token()),
    );

    let router = axum::Router::new().nest_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let addr = listener.local_addr()?;

    let signal = shutdown.clone();
    tokio::spawn(async move {
        let result = axum::serve(listener, router)
            .with_graceful_shutdown(async move { signal.cancelled_owned().await })
            .await;

        if let Err(err) = result {
            eprintln!("[MCP] server stopped with error: {err}");
        }
    });

    Ok(RunningServer { addr, shutdown })
}
