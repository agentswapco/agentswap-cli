// CLI boundary checks for Ethereum rollout, without credentials or external requests.
// Covers early agent refusal, quote routing and the advertised submission modes.
// Deps: compiled agentswap executable and std process.

use std::process::Command;

#[test]
fn ethereum_trade_and_policy_refuse_without_loading_a_signer() {
    for chain in ["1", "ethereum", "mainnet"] {
        for live in [false, true] {
            let address = format!("0x{}", "22".repeat(20));
            for command in ["trade", "policy"] {
                let mut process = Command::new(env!("CARGO_BIN_EXE_agentswap"));
                process.env_clear();
                if live { process.arg("--allow-trade"); }
                process.args([command, "--chainid", chain]);
                if command == "trade" {
                    process.args(["--from", "USDC", "--to", "WETH", "--amount", "1",
                        "--min-out", "1", "--proxy", &address, "--self-submit"]);
                } else { process.args(["--owner", &address, "--agent", &address]); }
                let output = process.output().unwrap();
                assert_eq!(output.status.code(), Some(1));
                let error = String::from_utf8_lossy(&output.stderr);
                assert!(error.contains("agent delegation is unavailable on Ethereum (1)"), "{command}: {error}");
            }
        }
    }
}

#[test]
fn ethereum_quote_reaches_the_service_and_help_names_broadcast() {
    let output = Command::new(env!("CARGO_BIN_EXE_agentswap")).env_clear()
        .args(["--url", "http://127.0.0.1:1", "quote", "--chainid", "1",
            "--from", "USDC", "--to", "WETH", "--amount", "1"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("request failed"), "{error}");
    let output = Command::new(env!("CARGO_BIN_EXE_agentswap")).env_clear()
        .args(["intent", "place", "--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    for text in ["--chainid", "--broadcast", "--self-submit", "Ethereum (1)", "no sponsored relay"] {
        assert!(help.contains(text), "missing {text}: {help}");
    }
    let flattened = help.split_whitespace().collect::<Vec<_>>().join(" ");
    for text in ["re-running after an error signs a new intent", "Exit status: 0 success", "A --broadcast error also exits 1"] {
        assert!(flattened.contains(text), "missing {text}: {help}");
    }
}

#[test]
fn ethereum_raw_token_addresses_reach_the_rpc() {
    let token = format!("0x{}", "55".repeat(20));
    let output = Command::new(env!("CARGO_BIN_EXE_agentswap")).env_clear()
        .env("AGENTSWAP_RPC_URL_1", "http://127.0.0.1:1")
        .args(["--url", "http://127.0.0.1:1", "quote", "--chainid", "1",
            "--from", &token, "--to", "WETH", "--amount", "1"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("failed to read RPC chain id"), "{error}");
}
