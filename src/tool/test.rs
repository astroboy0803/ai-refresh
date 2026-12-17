use super::*;
#[test]
fn classify_state_fail_closed_priority() {
    assert_eq!(
        classify_state(ToolKind::Codex, "", false),
        SessionState::Unknown
    );
    assert_eq!(
        classify_state(ToolKind::Codex, "›\nAllow this command?", false),
        SessionState::AwaitingApproval
    );
    assert_eq!(
        classify_state(ToolKind::Codex, "›", true),
        SessionState::Busy
    );
    assert_eq!(
        classify_state(ToolKind::Codex, "›", false),
        SessionState::Idle
    );
    assert_eq!(
        classify_state(ToolKind::Codex, "unrecognized", false),
        SessionState::Unknown
    )
}
#[test]
fn extract_explicit_conversation_id_only() {
    for (t, a, want) in [
        (
            ToolKind::Codex,
            vec!["codex", "resume", "0194-uuid"],
            Some("0194-uuid"),
        ),
        (ToolKind::Codex, vec!["codex", "resume", "--last"], None),
        (
            ToolKind::Claude,
            vec!["claude", "--resume", "abc-123"],
            Some("abc-123"),
        ),
        (ToolKind::Claude, vec!["claude", "--continue"], None),
        (
            ToolKind::Agy,
            vec!["agy", "--conversation", "conv-99"],
            Some("conv-99"),
        ),
        (ToolKind::Agy, vec!["agy", "-c"], None),
    ] {
        let a = a.into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(extract_conversation_id(t, &a).as_deref(), want)
    }
}
#[test]
fn build_resume_command_preserves_flags_drops_prompt() {
    let a = [
        "codex",
        "--model",
        "o3",
        "--sandbox",
        "workspace-write",
        "resume",
        "sess-1",
        "initial prompt",
    ]
    .map(String::from);
    let c = build_resume_command(
        ToolKind::Codex,
        "/bin/codex",
        &a,
        "sess-1",
        "/workspace/my repo",
    )
    .unwrap();
    assert!(c.starts_with("cd -- '/workspace/my repo' && "));
    let parsed = shell_words_for_test(c.split_once(" && ").unwrap().1);
    assert_eq!(
        parsed,
        vec![
            "/bin/codex",
            "resume",
            "--model",
            "o3",
            "--sandbox",
            "workspace-write",
            "sess-1"
        ]
    )
}
fn shell_words_for_test(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut chars = s.chars().peekable();
    while chars.peek().is_some() {
        while chars.peek() == Some(&' ') {
            chars.next();
        }
        if chars.peek().is_none() {
            break;
        }
        let mut word = String::new();
        let mut started = false;
        while let Some(c) = chars.peek().copied() {
            if c == ' ' {
                break;
            }
            if c == '\'' {
                started = true;
                chars.next();
                while let Some(q) = chars.next() {
                    if q == '\'' {
                        break;
                    }
                    word.push(q);
                }
            } else {
                started = true;
                word.push(c);
                chars.next();
            }
        }
        assert!(started);
        out.push(word);
    }
    out
}
#[test]
fn sensitive_settings_are_rejected() {
    let a = [
        "claude",
        "--settings",
        "/private/config.json",
        "--resume",
        "session-x",
    ]
    .map(String::from);
    assert!(build_resume_command(ToolKind::Claude, "claude", &a, "session-x", "/work").is_err())
}
#[test]
fn ambiguous_and_unsafe_resume() {
    for args in [
        vec!["codex", "resume", "--last", "sess"],
        vec!["codex", "resume", "sess", "--settings", "private"],
        vec!["codex", "--model", "resume", "sess"],
        vec!["codex", "resume", "bad\nid"],
        vec!["codex", "resume", "sess", "--model", "--settings"],
    ] {
        assert!(extract_conversation_id(
            ToolKind::Codex,
            &args.into_iter().map(String::from).collect::<Vec<_>>()
        )
        .is_none());
    }
    assert_eq!(
        extract_conversation_id(
            ToolKind::Codex,
            &["codex", "resume", "-m", "o3", "sess"].map(String::from)
        )
        .as_deref(),
        Some("sess")
    );
    for text in ["›\nunknown", "› draft", "›\n[y/N]", "⠙\n›"] {
        assert_ne!(
            classify_state(ToolKind::Codex, text, false),
            SessionState::Idle
        )
    }
}

#[test]
fn inline_ids_are_validated_and_rebuilt_once() {
    use ToolKind::*;
    for (tool, flag, canonical) in [
        (Agy, "--conversation", "--conversation"),
        (Agy, "--resume", "--conversation"),
        (Claude, "--resume", "--resume"),
    ] {
        let bin = tool.name();
        let args = [
            bin.into(),
            format!("{flag}=abc-123"),
            "--model".into(),
            "fixture".into(),
        ];
        assert_eq!(
            adapter(tool).conversation_id(&args).as_deref(),
            Some("abc-123")
        );
        let cmd = adapter(tool)
            .resume_command(bin, &args, "abc-123", "/work")
            .unwrap();
        let words = shell_words_for_test(cmd.split_once(" && ").unwrap().1);
        assert_eq!(words, [bin, canonical, "abc-123", "--model", "fixture"]);
        assert_eq!(
            adapter(tool).conversation_id(&words).as_deref(),
            Some("abc-123")
        );
        for bad in ["", "-last", "abc=def", "a b", "x\n", "a;echo"] {
            assert!(adapter(tool)
                .conversation_id(&[bin.into(), format!("{flag}={bad}")])
                .is_none());
        }
        for extra in [
            vec!["--resume=other"],
            vec!["-r", "abc-123"],
            vec!["--settings=private"],
        ] {
            let mut ambiguous = args.to_vec();
            ambiguous.extend(extra.into_iter().map(String::from));
            assert!(adapter(tool).conversation_id(&ambiguous).is_none());
        }
    }
    for (tool, arg) in [
        (Claude, "--conversation=x"),
        (Codex, "--resume=x"),
        (Agy, "--conversation-extra=x"),
    ] {
        assert!(adapter(tool)
            .conversation_id(&[tool.name().into(), arg.into()])
            .is_none());
    }
}

#[test]
fn idle_requires_an_empty_prompt_and_a_known_footer() {
    use SessionState::*;
    use ToolKind::*;
    for (tool, prompt, footer) in [
        (
            Codex,
            "› Ask Codex to do anything",
            "GPT-5.4 high · 90% left\n← for agents · ? for shortcuts",
        ),
        (
            Codex,
            "›",
            "gpt-5.4 medium    ← for agents · ? for shortcuts",
        ),
        (Claude, "❯", "──────────────────\n  ? for shortcuts"),
        (
            Agy,
            ">   ",
            "──────────────────\n? for shortcuts     auto · Gemini 3 Pro",
        ),
        (
            Agy,
            ">",
            "━━━━━━━━━━━━\n? for shortcuts    auto · Gemini 3 Flash",
        ),
    ] {
        let screen = format!("previous reply\n   {prompt}\n {footer}\n\n");
        assert_eq!(classify_state(tool, &screen, false), Idle, "{tool:?}");
        assert_eq!(classify_state(tool, &screen, true), Busy);
        for (marker, state) in [
            ("Allow this command?", AwaitingApproval),
            ("Do you want to proceed?", AwaitingApproval),
            ("Esc to interrupt", Busy),
        ] {
            assert_eq!(
                classify_state(tool, &format!("{marker}\n{screen}"), false),
                state
            );
        }
        for draft in [
            format!("{prompt} draft"),
            format!("{prompt}\nsecond line"),
            "draft".into(),
        ] {
            assert_eq!(
                classify_state(tool, &format!("{draft}\n{footer}"), false),
                Unknown
            );
        }
        assert_eq!(
            classify_state(tool, &format!("{screen}unknown"), false),
            Unknown
        );
    }
    for (tool, s) in [
        (Codex, "› Ask Codex to do anything"),
        (Codex, "› draft\nGPT-5.4\n← for agents · ? for shortcuts"),
        (Claude, "❯ draft\n─────────\n? for shortcuts"),
        (Agy, "> draft\n─────\n? for shortcuts auto · Gemini 3 Pro"),
        (Agy, ">"),
        (Agy, ">\n─────\n? for shortcuts auto · unrelated"),
        (Claude, "❯\n? for shortcuts draft"),
    ] {
        assert_eq!(classify_state(tool, s, false), Unknown);
    }
}

#[test]
fn approval_mentions_alone_are_inconclusive() {
    use SessionState::*;
    for (tool, screen) in [
        (
            ToolKind::Agy,
            "Auto-approve\n>\n─────────\n? for shortcuts auto · Gemini 3 Pro",
        ),
        (ToolKind::Codex, "Previously approved\n›"),
    ] {
        assert_eq!(classify_state(tool, screen, false), Unknown);
        assert_eq!(
            classify_state(tool, &format!("Allow this command?\n{screen}"), false),
            AwaitingApproval
        );
        assert_eq!(classify_state(tool, screen, true), Busy);
    }
}

#[test]
fn narrow_footer_warning_and_activity() {
    use SessionState::*;
    use ToolKind::*;
    for footer in [
        "← for agents ⚠ 1 warning · ctrl+w to view",
        "← for agents · ? for shortcuts  ⚠ 2 warnings · ctrl+w to view",
    ] {
        let s=format!("⚠ context left\n──────\n› Ask Codex to do anything\n──────\nGPT-5.4 low · 90%\n{footer}");
        assert_eq!(classify_state(Codex, &s, false), Idle);
        for active in [
            "esc to cancel",
            "esc to stop",
            "ctrl-c to interrupt",
            "Generating response",
        ] {
            assert_eq!(
                classify_state(Codex, &format!("{active}\n{s}"), false),
                Busy
            );
        }
        assert_eq!(
            classify_state(
                Codex,
                &s.replace("Ask Codex to do anything", "draft"),
                false
            ),
            Unknown
        );
        assert_ne!(classify_state(Codex, &format!("{s} draft"), false), Idle);
    }
    let auto = "Auto mode: edits & safe commands auto-approved (shift+tab to cycle)";
    for (prompt, footer) in [
        (auto, "? for shortcuts auto · Gemini 3 Pro · low"),
        ("", "? for shortcuts Gemini 3 Pro · low"),
        ("", "? for shortcuts"),
    ] {
        let screen = format!("────────\n> {prompt}\n────────\n{footer}");
        assert_eq!(classify_state(Agy, &screen, false), Idle);
        assert_ne!(
            classify_state(Agy, &screen.replace("> ", "> draft "), false),
            Idle
        );
        assert_eq!(
            classify_state(Agy, &format!("Allow tool?\n{screen}"), false),
            AwaitingApproval
        );
        assert_ne!(
            classify_state(Agy, &screen.replace("> ", "> draft\n"), false),
            Idle
        );
    }
}
#[test]
fn claude_restart_is_only_a_live_footer_offer() {
    for cmd in ["/restart", "/update"] {
        let offer = format!("Update installed · {cmd} to apply");
        let ready = format!("────────\n❯\n────────\n? for shortcuts     {offer}");
        assert_eq!(
            classify_state(ToolKind::Claude, &ready, false),
            SessionState::Idle
        );
        assert!(restart_footer(&ready));
        for s in [
            format!("{offer}\n❯"),
            format!("❯ {offer}"),
            format!("❯\n{offer}"),
            format!("{ready}\nother"),
            ready.replace("❯", "❯ draft"),
            ready.replace("installed", "not installed"),
        ] {
            assert!(!restart_footer(&s));
        }
    }
}
#[test]
fn clipped_auto_placeholder_does_not_accept_drafts() {
    let full = "Auto mode: edits & safe commands auto-approved (shift+tab to cycle)";
    for len in [34, 52] {
        let screen = format!(
            "─────────\n> {}...\n─────────\n? for shortcuts",
            &full[..len]
        );
        assert_eq!(
            classify_state(ToolKind::Agy, &screen, false),
            SessionState::Idle
        );
        assert_ne!(
            classify_state(ToolKind::Agy, &screen.replace("...", "... x"), false),
            SessionState::Idle
        );
    }
    let args = [
        "codex",
        "-c",
        "check_for_update_on_startup=false",
        "resume",
        "test",
    ]
    .map(String::from);
    assert_eq!(
        extract_conversation_id(ToolKind::Codex, &args).as_deref(),
        Some("test")
    );
    let bad = ["codex", "-c", "unknown", "resume", "test"].map(String::from);
    assert!(extract_conversation_id(ToolKind::Codex, &bad).is_none());
}
