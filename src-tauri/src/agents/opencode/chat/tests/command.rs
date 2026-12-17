use super::super::command::{incompatible_option, requested_session, rewrite};

const NAMES: [&str; 3] = ["opencode", "opencode.exe", "opencode.cmd"];
const URL: &str = "http://127.0.0.1:4711";

fn rewritten(line: &str) -> Option<String> {
    rewrite(line, &NAMES, URL, "ses_new")
}

#[test]
fn the_standalone_line_connects_to_the_server_and_the_new_session() {
    assert_eq!(
        rewritten("opencode --standalone").as_deref(),
        Some("opencode --server http://127.0.0.1:4711 --session ses_new")
    );
}

#[test]
fn a_resumed_line_names_the_session_to_keep() {
    let line = "opencode --standalone --session ses_old";
    assert_eq!(requested_session(line).as_deref(), Some("ses_old"));
    assert_eq!(
        rewrite(line, &NAMES, URL, "ses_old").as_deref(),
        Some("opencode --server http://127.0.0.1:4711 --session ses_old")
    );
}

#[test]
fn the_other_options_survive_in_order_and_a_quoted_prompt_stays_one_token() {
    let line = r#"opencode --standalone --session ses_old --prompt "Use the skill tool, then follow it." --auto"#;
    let expected = r#"opencode --server http://127.0.0.1:4711 --session ses_old --prompt "Use the skill tool, then follow it." --auto"#;
    assert_eq!(rewrite(line, &NAMES, URL, "ses_old").as_deref(), Some(expected));
}

#[test]
fn options_that_choose_another_session_are_dropped() {
    assert_eq!(
        rewritten("opencode.cmd -s ses_1 --standalone").as_deref(),
        Some("opencode.cmd --server http://127.0.0.1:4711 --session ses_new")
    );
    assert_eq!(requested_session("opencode --session=ses_2").as_deref(), Some("ses_2"));
    assert_eq!(
        rewritten("opencode --session=ses_2").as_deref(),
        Some("opencode --server http://127.0.0.1:4711 --session ses_new")
    );
}

#[test]
fn a_line_that_names_a_server_or_is_not_opencode_is_left_alone() {
    assert_eq!(rewritten("opencode --server http://elsewhere --session ses_1"), None);
    assert_eq!(rewritten("opencode --server=http://elsewhere"), None);
    assert_eq!(rewritten("claude --standalone"), None);
    assert_eq!(rewritten(""), None);
    assert_eq!(rewritten("   "), None);
}

#[test]
fn a_program_path_with_an_extension_is_recognised() {
    assert_eq!(
        rewritten(r"C:\Users\me\AppData\Roaming\npm\opencode.cmd --standalone").as_deref(),
        Some(r"C:\Users\me\AppData\Roaming\npm\opencode.cmd --server http://127.0.0.1:4711 --session ses_new")
    );
}

#[test]
fn an_unsafe_session_id_is_not_requested() {
    for line in
        ["opencode --session a;b", "opencode --session $(x)", "opencode --session", "opencode --session \"a b\""]
    {
        assert_eq!(requested_session(line), None, "{line}");
    }
    assert_eq!(requested_session("opencode --standalone"), None);
}

#[test]
fn continue_and_fork_leave_the_line_untouched_because_rewriting_them_would_change_their_meaning() {
    for option in ["--continue", "-c", "--fork"] {
        let line = format!("opencode --standalone {option}");
        assert_eq!(rewritten(&line), None, "{line}");
        assert_eq!(incompatible_option(&line, &NAMES), Some(option), "{line}");
    }
    assert_eq!(incompatible_option("opencode --standalone --session ses_1", &NAMES), None);
    assert_eq!(incompatible_option("opencode -s -c", &NAMES), None, "il valore di --session non e' un'opzione");
    assert_eq!(incompatible_option("claude --continue", &NAMES), None);
    assert_eq!(incompatible_option("", &NAMES), None);
}
