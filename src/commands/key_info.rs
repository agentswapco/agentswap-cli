// Key info command for cached API-key status and quota details.
// Exports: run.
// Deps: crate::client, comfy-table, eyre, serde_json.

use comfy_table::{presets::UTF8_FULL_CONDENSED, Table};
use eyre::Result;
use crate::client::Client;
use serde_json::Value;

pub async fn run(client: &Client, json: bool) -> Result<()> {
    let resp = client.key_info().await?;

    if json {
        println!("{}", serde_json::to_string_pretty(&resp)?);
        return Ok(());
    }

    let mut table = Table::new();
    table.load_preset(UTF8_FULL_CONDENSED);
    table.set_header(vec!["API Key Info", ""]);
    for (name, value) in rows(&resp) {
        table.add_row(vec![name.to_string(), value]);
    }
    println!("{table}");
    Ok(())
}

/// Only what the service reported: a missing field is shown as `-`, never as a zero balance.
fn rows(resp: &Value) -> Vec<(&'static str, String)> {
    let text = |name: &str| match &resp[name] {
        Value::Null => "-".to_string(),
        Value::String(value) => value.clone(),
        value => value.to_string(),
    };
    let active = resp["active"].as_bool().map_or("-", |active| if active { "active" } else { "deactivated" });
    let mut rows = vec![("Status", active.to_string()), ("Owner wallet", text("address"))];
    if let (Some(limit @ 1..), Some(used)) = (resp["free_daily_limit"].as_u64(), resp["free_daily_used"].as_u64()) {
        rows.push(("Free requests today (UTC)", format!("{} of {limit} left", limit.saturating_sub(used))));
    }
    let (total, used) = (resp["quota_total"].as_i64(), resp["quota_used"].as_u64());
    let remaining = match (total, used) {
        (Some(..0), _) => "unlimited".to_string(),
        (Some(total), Some(used)) => total.unsigned_abs().saturating_sub(used).to_string(),
        _ => "-".to_string(),
    };
    rows.push(("Quota Total", if total.is_some_and(|total| total < 0) { "unlimited".to_string() } else { text("quota_total") }));
    rows.push(("Quota Used", text("quota_used")));
    rows.push(("Quota Remaining", remaining));
    rows.push(("Requests per second", text("rate_limit_rps")));
    rows
}

#[cfg(test)]
mod tests {
    use super::rows;
    use serde_json::json;

    fn value(resp: serde_json::Value, name: &str) -> Option<String> {
        rows(&resp).into_iter().find(|(row, _)| *row == name).map(|(_, value)| value)
    }

    #[test]
    fn rows_show_what_the_service_returns() {
        let resp = json!({"address":"0xabc","scopes":["quote"],"quota_total":50,"quota_used":8,"rate_limit_rps":1,
            "active":true,"free_daily_limit":500,"free_daily_used":120});
        assert_eq!(value(resp.clone(), "Status").unwrap(), "active");
        assert_eq!(value(resp.clone(), "Owner wallet").unwrap(), "0xabc");
        assert_eq!(value(resp.clone(), "Quota Remaining").unwrap(), "42");
        assert_eq!(value(resp, "Free requests today (UTC)").unwrap(), "380 of 500 left");
    }

    #[test]
    fn unlimited_deactivated_and_missing_values_are_not_shown_as_zero() {
        let unlimited = json!({"quota_total":-1,"quota_used":3,"active":false,"free_daily_limit":0,"free_daily_used":0});
        assert_eq!(value(unlimited.clone(), "Quota Remaining").unwrap(), "unlimited");
        assert_eq!(value(unlimited.clone(), "Status").unwrap(), "deactivated");
        assert_eq!(value(unlimited, "Free requests today (UTC)"), None);
        assert_eq!(value(json!({}), "Quota Remaining").unwrap(), "-");
    }
}
