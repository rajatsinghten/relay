//! Interoperate with clients that probe for stateless MCP before initialization.
use rmcp::{
    RoleServer,
    model::{ClientJsonRpcMessage, ClientRequest, ErrorCode, ErrorData, ServerJsonRpcMessage},
    transport::{Transport, async_rw::AsyncRwTransport},
};

pub(crate) fn stdio() -> impl Transport<RoleServer, Error = std::io::Error> {
    let (input, output) = rmcp::transport::stdio();
    DiscoveryFallback(AsyncRwTransport::new_server(input, output))
}

struct DiscoveryFallback<T>(T);

impl<T: Transport<RoleServer>> Transport<RoleServer> for DiscoveryFallback<T> {
    type Error = T::Error;

    fn send(
        &mut self,
        message: ServerJsonRpcMessage,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
        self.0.send(message)
    }

    async fn receive(&mut self) -> Option<ClientJsonRpcMessage> {
        loop {
            let message = self.0.receive().await?;
            // Antigravity sends server/discover first. Returning Method Not Found
            // signals it to use initialize on the same stream. Passing the probe
            // to rmcp 1.8 instead closes the connection before the handshake.
            if let ClientJsonRpcMessage::Request(req) = &message
                && let ClientRequest::CustomRequest(custom) = &req.request
                && custom.method == "server/discover"
            {
                let error = ErrorData::new(ErrorCode::METHOD_NOT_FOUND, "Method not found", None);
                self.0
                    .send(ServerJsonRpcMessage::error(error, Some(req.id.clone())))
                    .await
                    .ok()?;
                continue;
            }
            return Some(message);
        }
    }

    async fn close(&mut self) -> Result<(), Self::Error> {
        self.0.close().await
    }
}
