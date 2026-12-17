use super::super::command::{requested_thread, rewrite};

const NAMES: [&str; 3] = ["codex", "codex.exe", "codex.cmd"];
const URL: &str = "ws://127.0.0.1:5000";
const ENV: &str = "TOKEN_ENV";

fn rewritten(line: &str) -> Option<String> {
    rewrite(line, &NAMES, URL, ENV)
}

const REMOTE: &str = "--remote ws://127.0.0.1:5000 --remote-auth-token-env TOKEN_ENV";

#[test]
fn a_new_session_connects_to_the_tab_server_and_drops_no_daemon() {
    assert_eq!(
        rewritten("codex --no-daemon --profile cli-companion").as_deref(),
        Some(format!("codex {REMOTE} --profile cli-companion").as_str())
    );
}

#[test]
fn model_effort_and_the_skill_prompt_stay_as_they_were() {
    let line = r#"codex --no-daemon --profile cli-companion --model gpt-x -c model_reasoning_effort=high "Load and follow the review skill.""#;
    assert_eq!(
        rewritten(line).as_deref(),
        Some(
            format!(
                r#"codex {REMOTE} --profile cli-companion --model gpt-x -c model_reasoning_effort=high "Load and follow the review skill.""#
            )
            .as_str()
        )
    );
}

#[test]
fn a_resumed_session_puts_the_server_options_after_its_id() {
    assert_eq!(
        rewritten("codex --no-daemon --profile cli-companion resume 019abc-def").as_deref(),
        Some(format!("codex --profile cli-companion resume 019abc-def {REMOTE}").as_str())
    );
    // Senza id (`--last`) le opzioni seguono il sottocomando.
    assert_eq!(rewritten("codex resume --last").as_deref(), Some(format!("codex resume {REMOTE} --last").as_str()));
}

#[test]
fn the_program_can_have_a_path_an_extension_or_quotes() {
    let line = r#""C:\Program Files\nodejs\codex.cmd" --no-daemon --profile p"#;
    assert_eq!(
        rewritten(line).as_deref(),
        Some(format!(r#""C:\Program Files\nodejs\codex.cmd" {REMOTE} --profile p"#).as_str())
    );
    assert!(rewritten("C:/tools/codex.exe --no-daemon").is_some());
    assert!(rewritten("CODEX --no-daemon").is_some());
}

#[test]
fn a_line_that_is_not_codex_or_already_has_a_server_is_left_alone() {
    for line in [
        "ls -la",
        "",
        "   ",
        "mycodex --no-daemon",
        "codex --remote ws://10.0.0.1:9 --profile p",
        "codex --remote=ws://10.0.0.1:9",
        "codex --remote-auth-token-env OTHER",
        "codex --remote-auth-token-env=OTHER",
    ] {
        assert_eq!(rewritten(line), None, "{line:?}");
    }
}

#[test]
fn the_token_is_never_part_of_the_line() {
    let line = rewritten("codex --no-daemon").expect("riga riscritta");
    // La riga porta solo il NOME della variabile.
    assert!(line.contains("--remote-auth-token-env TOKEN_ENV") && !line.contains("Bearer"));
}

#[test]
fn the_requested_thread_is_the_id_after_resume() {
    assert_eq!(requested_thread("codex --no-daemon --profile p resume 019abc").as_deref(), Some("019abc"));
    assert_eq!(requested_thread(r#"codex resume "019abc""#).as_deref(), Some("019abc"));
    for line in [
        "codex --no-daemon --profile p",
        "codex resume",
        "codex resume --last",
        "codex resume ../strano",
        r#"codex "Load and follow the resume skill.""#,
        "",
    ] {
        assert_eq!(requested_thread(line), None, "{line:?}");
    }
}
