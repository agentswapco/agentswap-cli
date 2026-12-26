// HTTP client settings shared by every request to an AgentSwap service.
// Exports: builder, identify_as_mcp. Deps: reqwest.
use std::sync::OnceLock;

const CLI_USER_AGENT: &str = concat!("agentswap-cli/", env!("CARGO_PKG_VERSION"));
const MCP_USER_AGENT: &str = concat!("agentswap-mcp/", env!("CARGO_PKG_VERSION"));
static USER_AGENT: OnceLock<&str> = OnceLock::new();

/// Call before the first client is built: this process serves MCP.
pub(crate) fn identify_as_mcp() {
    let _ = USER_AGENT.set(MCP_USER_AGENT);
}

/// No redirects: reqwest does not strip custom API, session or payment headers when it follows one.
pub(crate) fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(*USER_AGENT.get_or_init(|| CLI_USER_AGENT))
}
