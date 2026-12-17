use crate::{
    host::shell_escape_posix,
    model::{SessionState, ToolKind},
};

pub trait ToolAdapter: Send + Sync {
    fn kind(&self) -> ToolKind;
    fn classify(&self, screen: &str, children: bool) -> SessionState {
        classify_state(self.kind(), screen, children)
    }
    fn conversation_id(&self, argv: &[String]) -> Option<String> {
        extract_conversation_id(self.kind(), argv)
    }
    fn resume_command(
        &self,
        bin: &str,
        argv: &[String],
        id: &str,
        cwd: &str,
    ) -> Result<String, &'static str> {
        build_resume_command(self.kind(), bin, argv, id, cwd)
    }
    fn exit_sequence(&self) -> &'static str {
        "/exit"
    }
    fn detect_error(&self, screen: &str) -> Option<String> {
        let s = screen.to_lowercase();
        [
            "session not found",
            "conversation not found",
            "unknown option",
            "invalid uuid",
            "invalid conversation",
        ]
        .iter()
        .find(|x| s.contains(**x))
        .map(|x| (*x).to_owned())
    }
}
pub struct Adapter(pub ToolKind);
impl ToolAdapter for Adapter {
    fn kind(&self) -> ToolKind {
        self.0
    }
}
pub fn classify_state(tool: ToolKind, screen: &str, children: bool) -> SessionState {
    if screen.trim().is_empty() {
        return SessionState::Unknown;
    }
    let lines: Vec<_> = screen
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(15)
        .collect();
    // Exclude only a structurally verified placeholder, never free-form input.
    let placeholder = tool == ToolKind::Agy
        && lines.get(2).is_some_and(|l| auto_hint(l))
        && idle_with_footer(tool, &lines);
    let t = if placeholder {
        lines
            .iter()
            .enumerate()
            .filter_map(|(i, s)| (i != 2).then_some(*s))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        lines.join("\n")
    }
    .to_lowercase();
    // Settings and past approvals are inconclusive. Preserve independent dialog signals.
    let dialog = t
        .replace("auto-approve", "")
        .replace("auto approve", "")
        .replace("approved", "")
        .replace("--approve-for-me", "");
    if [
        "approve",
        "approval",
        "permission",
        "allow",
        "proceed",
        "yes / no",
        "[y/n]",
        "confirm",
        "trust this",
        "yes/no",
    ]
    .iter()
    .any(|x| dialog.contains(x))
    {
        return SessionState::AwaitingApproval;
    }
    if children
        || t.chars().any(|c| matches!(c, '⠁'..='⣿'))
        || [
            "thinking",
            "working",
            "esc to interrupt",
            "esc to cancel",
            "esc to stop",
            "ctrl-c to",
            "generating response",
            "ctrl+c to",
            "running",
            "streaming",
        ]
        .iter()
        .any(|x| t.contains(x))
    {
        return SessionState::Busy;
    }
    if dialog != t {
        return SessionState::Unknown;
    }
    let last = lines[0].trim();
    let idle = match tool {
        ToolKind::Codex => matches!(last, "›" | "codex>"),
        ToolKind::Claude => matches!(last, "❯" | "claude>"),
        ToolKind::Agy => matches!(last, "agy>" | "❯"),
    };
    if idle
        || placeholder
        || idle_with_footer(tool, &lines)
        || (tool == ToolKind::Claude && restart_footer(screen))
    {
        SessionState::Idle
    } else {
        SessionState::Unknown
    }
}
pub(crate) fn restart_footer(screen: &str) -> bool {
    let mut lines = screen
        .lines()
        .rev()
        .map(str::trim)
        .filter(|l| !l.is_empty());
    let Some(last) = lines.next() else {
        return false;
    };
    let footer = last.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = footer.strip_prefix("? for shortcuts ").unwrap_or(&footer);
    let text = text
        .strip_prefix("Update installed · ")
        .or_else(|| text.strip_prefix("Update installed "))
        .unwrap_or(text);
    let rule = |line: &str| line.chars().count() >= 5 && line.chars().all(|c| c == '─' || c == '━');
    matches!(text, "/restart to apply" | "/update to apply")
        && lines.next().is_some_and(rule)
        && lines.next() == Some("❯")
        && lines.next().is_some_and(rule)
}
fn auto_hint(row: &str) -> bool {
    const FULL: &str = "Auto mode: edits & safe commands auto-approved (shift+tab to cycle)";
    let Some(hint) = row.trim().strip_prefix("> ") else {
        return false;
    };
    hint == FULL
        || hint
            .strip_suffix("...")
            .is_some_and(|p| p.len() >= 34 && FULL.starts_with(p))
}
fn codex_footer(footer: &str) -> Option<&str> {
    let prefix = if let Some((prefix, warning)) = footer.split_once(" ⚠ ") {
        let words: Vec<_> = warning.split_whitespace().collect();
        let [count, "warning" | "warnings", "·", key, "to", "view"] = words.as_slice() else {
            return None;
        };
        if !count.parse::<u32>().is_ok_and(|v| v > 0)
            || !(key.eq_ignore_ascii_case("ctrl+w")
                || key
                    .strip_prefix(['f', 'F'])
                    .and_then(|v| v.parse::<u8>().ok())
                    .is_some_and(|n| (1..=12).contains(&n)))
        {
            return None;
        }
        prefix
    } else {
        footer
    };
    prefix
        .strip_suffix("← for agents · ? for shortcuts")
        .or_else(|| prefix.strip_suffix("← for agents"))
}
// Lines are newest first. Never search past an unrecognized line for an older prompt.
fn idle_with_footer(tool: ToolKind, lines: &[&str]) -> bool {
    let divider = |line: &&str| {
        let line = line.trim();
        line.chars().count() >= 3
            && line
                .chars()
                .all(|c| matches!(c, '─' | '━' | '╌' | '═' | '-'))
    };
    let footer = lines[0].split_whitespace().collect::<Vec<_>>().join(" ");
    let rest = &lines[1..];
    let prompt_after_divider = |rows: &[&str], allowed: &[&str]| {
        let index = usize::from(rows.first().is_some_and(divider));
        rows.get(index).is_some_and(|p| allowed.contains(&p.trim()))
    };
    match tool {
        ToolKind::Codex => {
            let Some(model) = codex_footer(&footer) else {
                return false;
            };
            let (model, rows) = if model.is_empty() {
                let Some((row, tail)) = rest.split_first() else {
                    return false;
                };
                (row.trim(), tail)
            } else {
                (model.trim_end(), rest)
            };
            let lower = model.to_ascii_lowercase();
            let Some(version) = lower
                .strip_prefix("gpt-")
                .or_else(|| lower.strip_prefix("gpt "))
            else {
                return false;
            };
            version.starts_with(|c: char| c.is_ascii_digit())
                && prompt_after_divider(rows, &["›", "› Ask Codex to do anything", "codex>"])
        }
        ToolKind::Claude => {
            footer == "? for shortcuts" && prompt_after_divider(rest, &["❯", "claude>"])
        }
        ToolKind::Agy => {
            let framed = rest.get(2).is_some_and(divider);
            let model = footer
                .strip_prefix("? for shortcuts auto · Gemini ")
                .or_else(|| footer.strip_prefix("? for shortcuts Gemini "));
            let known =
                model.is_some_and(|v| !v.is_empty()) || (framed && footer == "? for shortcuts");
            known
                && rest.first().is_some_and(divider)
                && rest.get(1).is_some_and(|p| {
                    matches!(p.trim(), ">" | "❯" | "agy>") || (framed && auto_hint(p))
                })
        }
    }
}
pub fn extract_conversation_id(t: ToolKind, a: &[String]) -> Option<String> {
    parse(t, a).map(|(id, _)| id)
}
fn parse(t: ToolKind, argv: &[String]) -> Option<(String, Vec<String>)> {
    let mut args = vec![];
    let mut id = None;
    let mut resume = false;
    let mut it = argv.iter().skip(1);
    while let Some(arg) = it.next() {
        let x = arg.as_str();
        if t == ToolKind::Codex && x == "resume" && !resume {
            resume = true;
            continue;
        }
        if t == ToolKind::Codex && x == "-c" {
            let value = it.next()?;
            if value != "check_for_update_on_startup=false" {
                return None;
            }
            args.extend([arg.clone(), value.clone()]);
            continue;
        }
        if t == ToolKind::Codex && matches!(x, "-C" | "--cd") {
            let dir = it.next()?;
            if dir.starts_with('-') || dir.is_empty() {
                return None;
            }
            continue;
        }
        let (flag, inline) = x
            .split_once('=')
            .map_or((x, None), |(flag, v)| (flag, Some(v)));
        if matches!(
            (t, flag),
            (ToolKind::Claude, "--resume") | (ToolKind::Agy, "--conversation" | "--resume")
        ) || matches!(
            (t, x),
            (ToolKind::Claude, "-r" | "--session-id") | (ToolKind::Agy, "-r")
        ) {
            let value = match inline {
                Some(v) => v,
                None => it.next()?.as_str(),
            };
            if id.replace(value.to_owned()).is_some() {
                return None;
            }
            continue;
        }
        let (keep, value) = match t {
            ToolKind::Codex => (
                [
                    "-m",
                    "--model",
                    "-p",
                    "--profile",
                    "-s",
                    "--sandbox",
                    "-a",
                    "--ask-for-approval",
                    "--add-dir",
                    "--enable",
                    "--disable",
                ]
                .contains(&x),
                true,
            ),
            ToolKind::Claude => (
                [
                    "--model",
                    "--fallback-model",
                    "--permission-mode",
                    "--agent",
                    "--add-dir",
                    "--allowedTools",
                    "--allowed-tools",
                    "--disallowedTools",
                    "--disallowed-tools",
                ]
                .contains(&x),
                true,
            ),
            ToolKind::Agy => (
                [
                    "--model",
                    "--mode",
                    "--effort",
                    "--agent",
                    "--project",
                    "--add-dir",
                    "--sandbox",
                ]
                .contains(&x),
                true,
            ),
        };
        let simple = match t {
            ToolKind::Codex => [
                "--search",
                "--no-alt-screen",
                "--no-daemon",
                "--approve-for-me",
                "--dangerously-bypass-approvals-and-sandbox",
                "--dangerously-bypass-hook-trust",
            ]
            .contains(&x),
            ToolKind::Claude => [
                "--strict-mcp-config",
                "--verbose",
                "--dangerously-skip-permissions",
                "--allow-dangerously-skip-permissions",
                "--chrome",
                "--no-chrome",
            ]
            .contains(&x),
            ToolKind::Agy => ["--dangerously-skip-permissions"].contains(&x),
        };
        if keep && value {
            let v = it.next()?;
            if v.is_empty() || v.starts_with('-') || v.chars().any(char::is_control) {
                return None;
            }
            args.extend([arg.clone(), v.clone()]);
        } else if simple {
            args.push(arg.clone())
        } else if x.starts_with('-') {
            return None;
        } else if resume && id.is_none() {
            id = Some(arg.clone())
        } else if id.is_none() || it.next().is_some() {
            return None;
        }
    }
    let id = id?;
    if !id.as_bytes().first()?.is_ascii_alphanumeric()
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return None;
    }
    Some((id, args))
}
pub fn build_resume_command(
    t: ToolKind,
    bin: &str,
    argv: &[String],
    id: &str,
    cwd: &str,
) -> Result<String, &'static str> {
    let (found, args) = parse(t, argv).ok_or("unsafe or ambiguous arguments")?;
    if found != id {
        return Err("conversation mismatch");
    }
    let mut cmd = vec![shell_escape_posix(bin)?];
    match t {
        ToolKind::Codex => cmd.push("resume".into()),
        ToolKind::Claude => {
            cmd.push("--resume".into());
            cmd.push(shell_escape_posix(id)?)
        }
        ToolKind::Agy => {
            cmd.push("--conversation".into());
            cmd.push(shell_escape_posix(id)?)
        }
    }
    for a in args {
        cmd.push(shell_escape_posix(&a)?)
    }
    if t == ToolKind::Codex {
        cmd.push(shell_escape_posix(id)?)
    }
    Ok(format!(
        "cd -- {} && {}",
        shell_escape_posix(cwd)?,
        cmd.join(" ")
    ))
}
pub fn adapter(t: ToolKind) -> Adapter {
    Adapter(t)
}
#[cfg(test)]
mod test;
