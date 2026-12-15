//! Limiti dell'account via app-server stdio. L'autenticazione resta nella CLI.
//! Il frontend interroga ogni tre minuti soltanto con "Mostra utilizzo" attivo.
use super::{program, Codex};
use crate::agents::{LimitWindow, UsageLimits, UsageLimitsReply};
use crate::platform::Target;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BYTES: u64 = 1024 * 1024;

fn parse_limits(result: &Value) -> Option<UsageLimitsReply> {
    // Alcuni piani hanno solo la settimana, in "primary". Le altre quote
    // (ad esempio le review) non devono apparire come limiti della chat.
    let limits = result.pointer("/rateLimitsByLimitId/codex").or_else(|| result.get("rateLimits"))?;
    if limits["limitId"].as_str().is_some_and(|id| id != "codex") {
        return None;
    }
    let window = |minutes: u64| {
        let w = ["primary", "secondary"]
            .iter()
            .map(|key| &limits[*key])
            .find(|w| w["windowDurationMins"].as_u64() == Some(minutes))?;
        let used_percentage = w["usedPercent"].as_f64().filter(|n| *n >= 0.)?;
        let resets_at = w["resetsAt"]
            .as_i64()
            .and_then(|secs| DateTime::<Utc>::from_timestamp(secs, 0))
            .map(|date| date.to_rfc3339());
        Some(LimitWindow { used_percentage, resets_at })
    };
    let five_hour = window(300);
    let seven_day = window(10080);
    (five_hour.is_some() || seven_day.is_some()).then(|| UsageLimitsReply {
        state: "ok".into(),
        five_hour,
        seven_day,
        message: None,
    })
}

fn exchange(input: impl Read, mut output: impl Write) -> Option<UsageLimitsReply> {
    let client = json!({"name":"cli_companion","title":"cli-companion","version":env!("CARGO_PKG_VERSION")});
    writeln!(output, "{}", json!({"id":1,"method":"initialize","params":{"clientInfo":client}})).ok()?;
    output.flush().ok()?;
    let mut initialized = false;
    for line in BufReader::new(input.take(MAX_BYTES)).lines() {
        let Ok(msg) = serde_json::from_str::<Value>(&line.ok()?) else { continue };
        if msg.get("method").is_some() {
            continue;
        }
        match msg["id"].as_u64() {
            Some(1) if !initialized => {
                msg.get("result")?;
                writeln!(output, "{}", json!({"method":"initialized"})).ok()?;
                writeln!(output, "{}", json!({"id":2,"method":"account/rateLimits/read"})).ok()?;
                output.flush().ok()?;
                initialized = true;
            }
            Some(2) if initialized => return parse_limits(&msg["result"]),
            _ => {}
        }
    }
    None
}

fn fetch(target: &Target) -> Option<UsageLimitsReply> {
    let mut child = target
        .command(&program(target)?)
        .args(["app-server", "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let reader = child.stdout.take()?;
    let writer = child.stdin.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(exchange(reader, writer));
    });
    let result = rx.recv_timeout(TIMEOUT);
    // Dopo la risposta, la chiusura di stdin fa terminare il server.
    if result.is_ok() {
        for _ in 0..25 {
            if let Ok(Some(_)) = child.try_wait() {
                return result.ok().flatten();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    result.ok().flatten()
}

impl UsageLimits for Codex {
    fn limits(&self, target: &Target) -> UsageLimitsReply {
        fetch(target).unwrap_or_else(|| {
            UsageLimitsReply::status(
                "unavailable",
                Some("Limiti non disponibili. Verifica l'accesso a Codex con ChatGPT."),
            )
        })
    }
    fn notice(&self) -> &'static str {
        "Codex mostra solo i limiti comunicati dal piano ChatGPT attivo nella CLI."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_windows_and_reset_times_from_cli() {
        let response = json!({"id":2,"result":{"rateLimits":{
            "primary":{"usedPercent":35,"windowDurationMins":300,"resetsAt":1700000000},
            "secondary":{"usedPercent":0,"windowDurationMins":10080,"resetsAt":null}
        }}});
        let data = format!("{{\"id\":1,\"result\":{{}}}}\n{{\"method\":\"account/updated\"}}\n{response}\n");
        let mut output = Vec::new();
        let reply = exchange(data.as_bytes(), &mut output).unwrap();
        let short = reply.five_hour.unwrap();
        assert_eq!(short.used_percentage, 35.);
        assert_eq!(short.resets_at.as_deref(), Some("2023-11-14T22:13:20+00:00"));
        assert_eq!(reply.seven_day.unwrap(), LimitWindow { used_percentage: 0., resets_at: None });
        let messages: Vec<Value> =
            String::from_utf8(output).unwrap().lines().map(|s| serde_json::from_str(s).unwrap()).collect();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[2]["method"], "account/rateLimits/read");
    }

    #[test]
    fn weekly_only_does_not_invent_a_short_window() {
        let result = json!({"rateLimits":{"limitId":"other","primary":{"windowDurationMins":300,"usedPercent":80}},
            "rateLimitsByLimitId":{"codex":{"primary":{"windowDurationMins":10080,"usedPercent":23},"secondary":null}}});
        let reply = parse_limits(&result).unwrap();
        assert!(reply.five_hour.is_none());
        assert_eq!(reply.seven_day.unwrap().used_percentage, 23.);
    }

    #[test]
    fn unknown_windows_bad_payload_and_no_login_are_unavailable() {
        for w in [
            json!({"windowDurationMins":60,"usedPercent":80}),
            json!({"windowDurationMins":300,"usedPercent":-1}),
            json!({}),
        ] {
            assert!(parse_limits(&json!({"rateLimits":{"primary":w}})).is_none());
        }
        let input = b"{\"id\":1,\"result\":{}}\n{\"id\":2,\"error\":{\"code\":-32600}}\n";
        assert!(exchange(&input[..], Vec::new()).is_none());
    }

    #[test]
    #[ignore = "richiede Codex CLI con un account ChatGPT attivo"]
    fn read_live_limits() {
        assert_eq!(Codex.limits(&Target::Windows).state, "ok");
    }
}
