"""Opt-in macOS test. Two user turns per tool, on a new private server only."""

import ctypes
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

HOME = Path.home()
TMUX = shutil.which("tmux")
UUID = r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"
ENV = dict(
    HOME=str(HOME),
    PATH=os.environ["PATH"],
    LANG="en_US.UTF-8",
    USER=os.environ["USER"],
    DISABLE_AUTOUPDATER="1",
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC="1",
    TERM="xterm-256color",
)
for key in ("TMPDIR", "LOGNAME"):
    if key in os.environ:
        ENV[key] = os.environ[key]


def run(args, cwd, timeout=12, env=ENV):
    p = subprocess.run(
        args,
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        cwd=cwd,
        timeout=timeout,
    )
    if p.returncode:
        print(
            "command failed",
            Path(args[0]).name,
            p.returncode,
            re.findall(r"\(-?\d+\)", p.stderr.decode(errors="replace")),
            flush=True,
        )
        raise RuntimeError("command failed")
    return p.stdout.decode(errors="replace").strip()


def require(ok, label):
    if not ok:
        raise ValueError(label)


def inspect(pid, tool, cwd, args):
    lib = ctypes.CDLL(None)
    buf = ctypes.create_string_buffer(4096)
    require(
        lib.proc_pidpath(pid, buf, len(buf)) > 0
        and Path(buf.value.decode()) == Path(shutil.which(tool)).resolve(),
        "image",
    )
    raw = ctypes.create_string_buffer(1024 * 1024)
    size = ctypes.c_size_t(len(raw))
    mib = (ctypes.c_int * 3)(1, 49, pid)
    require(
        lib.sysctl(mib, 3, raw, ctypes.byref(size), None, 0) == 0, "argv unavailable"
    )
    data = raw.raw[: size.value]
    argc = int.from_bytes(data[:4], "little")
    argv = data[4:].split(b"\0", 1)[1].lstrip(b"\0").split(b"\0")[:argc]
    require(argv[1:] == [a.encode() for a in args], "argv mismatch")
    files = run(["/usr/sbin/lsof", "-nP", "-a", "-p", str(pid), "-F0fn"], cwd)
    paths = [Path(x[1:]) for x in files.split("\0") if x.startswith("n/")]
    require(
        any(
            field.startswith("fcwd\0") and ("n" + str(cwd)) in field.split("\0")
            for field in files.split("\n")
        ),
        "cwd mismatch",
    )
    ids = set()
    for p in paths:
        if (
            tool == "codex"
            and p.parent == HOME / ".codex/thread-writer-locks"
            and p.suffix == ".lock"
        ):
            if re.fullmatch(UUID, p.stem):
                ids.add(p.stem)
        if (
            tool == "agy"
            and p.parent == HOME / ".gemini/antigravity-cli/conversations"
            and p.suffix == ".db"
        ):
            if re.fullmatch(UUID, p.stem):
                ids.add(p.stem)
    if tool == "claude":
        meta = HOME / ".claude/sessions" / f"{pid}.json"
        if meta.is_file():
            obj = json.loads(meta.read_bytes())
            if obj.get("pid") == pid and re.fullmatch(UUID, obj.get("sessionId", "")):
                ids.add(obj["sessionId"])
    return ids


def shape(screen):
    s = screen.lower()
    return [
        key
        for key in (
            "trust",
            "welcome",
            "sign in",
            "login",
            "failed",
            "error",
            "quota",
            "limit reached",
            "permission",
            "press enter",
            "conversation id",
            "shortcuts",
            "ask codex",
            "approve",
            "warning",
            "esc to",
            "resume",
            "update",
            "gemini",
            "gpt-",
            "no such",
            "invalid",
            "not found",
            "choose",
            "continue",
        )
        if key in s
    ]


def tui(root, tool, code):
    env = ENV.copy()
    if tool == "claude":
        for key in ("ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN"):
            if key in os.environ:
                env[key] = os.environ[key]
    cwd = root / tool
    cwd.mkdir(mode=0o700, exist_ok=False)
    sock = cwd / ("s" + secrets.token_hex(3))
    cmd = [TMUX, "-S", str(sock), "-f", "/dev/null"]

    def tm(*args):
        return run([*cmd, *args], cwd, env=env)

    def screen():
        return tm("capture-pane", "-p", "-t", pane)

    def check():
        fields = tm(
            "list-panes",
            "-a",
            "-F",
            "#{pane_id}|#{pane_pid}|#{pane_tty}|#{synchronize-panes}|#{pane_in_mode}|#{pane_dead}",
        ).split("|")
        require(
            len(fields) == 6
            and fields[:3] == [pane, str(pid), tty]
            and fields[3] in ("0", "off")
            and fields[4:] == ["0", "0"],
            "target changed",
        )
        ps = run(["/bin/ps", "-p", str(pid), "-o", "pgid=,tpgid=,tty="], cwd).split()
        require(
            len(ps) == 3 and ps[0] == ps[1] and "/dev/" + ps[2] == tty, "foreground"
        )
        return inspect(pid, tool, cwd, args)

    def send(*keys):
        check()
        tm("send-keys", "-t", pane, *keys)

    def exited():
        return tm("display-message", "-p", "-t", pane, "#{pane_dead}") == "1"

    ident = str(uuid.uuid4()) if tool == "claude" else None
    common = {
        "codex": [
            "--no-daemon",
            "--no-alt-screen",
            "-s",
            "read-only",
            "-a",
            "never",
            "-c",
            "check_for_update_on_startup=false",
        ],
        "claude": [
            "--strict-mcp-config",
            "--tools",
            "",
            "--permission-mode",
            "dontAsk",
        ],
        "agy": ["--effort", "low"],
    }[tool]
    viewer = None
    try:
        tm("new-session", "-d", "-x", "118", "-y", "34", "/bin/sleep", "600")
        pane = tm("display-message", "-p", "#{pane_id}")
        tm("set-window-option", "-t", pane, "synchronize-panes", "off")
        tm("set-window-option", "-t", pane, "remain-on-exit", "on")
        if tool == "codex":
            viewer = run(
                [
                    "/usr/bin/osascript",
                    "-e",
                    """on run argv
set shellCmd to item 1 of argv
tell application id "com.googlecode.iterm2"
set w to (create window with default profile command shellCmd)
return (get unique ID of current session of current tab of w)
end tell
end run""",
                    shlex.join([TMUX, "-S", str(sock), "attach-session", "-r"]),
                ],
                cwd,
            )
            require(bool(viewer), "viewer")
        for turn in (1, 2):
            if turn == 1:
                prompt = f"Memorize the random code {code} in this chat only. No tools, files or external memory. Reply with just the concatenation of PINE and 472."
                flags = ["--session-id", ident] if tool == "claude" else []
            else:
                require(bool(ident and re.fullmatch(UUID, ident)), "ambiguous id")
                prompt = "No tools, files or external memory. Recall my random code from the prior turn. Reply only with KITE: immediately followed by that code."
                require(code not in prompt, "answer leaked")
                flags = [
                    {"codex": "resume", "claude": "--resume", "agy": "--conversation"}[
                        tool
                    ],
                    ident,
                ]
            args = common + flags + (["-i"] if tool == "agy" else []) + [prompt]
            exe = shutil.which(tool)
            protection = (
                '(version 1)(allow default)(deny file-write* (subpath "/opt") (subpath "/usr") (subpath "/Applications") (subpath "/Library") (subpath "/System") (subpath "'
                + str(Path(exe).resolve().parent)
                + '") (subpath "'
                + str(HOME / ".local/bin")
                + '"))'
            )
            require(turn == 1 or exited(), "still live")
            tm(
                "respawn-pane",
                *(["-k"] if turn == 1 else []),
                "-t",
                pane,
                "-c",
                str(cwd),
                "/usr/bin/sandbox-exec",
                "-p",
                protection,
                exe,
                *args,
            )
            pid = int(tm("display-message", "-p", "-t", pane, "#{pane_pid}"))
            tty = tm("display-message", "-p", "-t", pane, "#{pane_tty}")
            start = time.monotonic()
            accepted = False
            success = False
            seen = set()
            while time.monotonic() - start < 85:
                time.sleep(1)
                if exited():
                    break
                text = screen()
                seen.update(shape(text))
                flat = "".join(text.split())
                if ("PINE472" if turn == 1 else "KITE:" + code) in flat:
                    success = True
                    break
                trust = "trust" in text.lower()
                selected = re.search(
                    r"(?im)^\s*[›❯>➜●→]\s*(?:1[.)]\s*)?(?:yes|trust|i trust)", text
                )
                choice = re.search(
                    r"(?im)1[.)]\s*yes,? i trust|yes,? i trust this (?:folder|directory|workspace)|trust (?:this )?(?:folder|workspace)",
                    text,
                )
                if trust and not accepted and not seen.intersection(["trust checked"]):
                    print(
                        tool,
                        "trust check",
                        str(cwd) in text,
                        bool(selected),
                        bool(choice),
                        "enter" in text.lower(),
                        bool(
                            re.search(
                                r"(?i)trust.*(folder|workspace|directory|project|files)",
                                text,
                            )
                        ),
                        flush=True,
                    )
                    seen.add("trust checked")
                if (
                    not accepted
                    and trust
                    and (selected or (choice and "enter" in text.lower()))
                    and str(cwd) in text
                    and re.search(
                        "(?i)trust.*(folder|workspace|directory|project|files)", text
                    )
                ):
                    print(tool, "verified private workspace trust prompt", flush=True)
                    send("Enter")
                    accepted = True
                if (
                    time.monotonic() - start > 15
                    and not accepted
                    and any(
                        x in seen
                        for x in ["sign in", "limit reached", "login", "trust", "quota"]
                    )
                ):
                    break
            print(tool, turn, "reply", success, "shape", sorted(seen), flush=True)
            require(success and not exited(), "no confirmed response")
            time.sleep(2)
            ids = check()
            print(tool, turn, "cwd+argv verified", "PID ids", len(ids), flush=True)
            require(len(ids) <= 1, "multiple IDs")
            if ids:
                mapped = next(iter(ids))
                require(ident in (None, mapped), "id conflict")
                ident = mapped
            if turn == 1 and viewer is None:
                tm(
                    "resize-window",
                    "-t",
                    tm("display-message", "-p", "-t", pane, "#{window_id}"),
                    "-x",
                    "56",
                    "-y",
                    "28",
                )
                time.sleep(1)
                print(tool, "narrow", shape(screen()), flush=True)
                tm(
                    "resize-window",
                    "-t",
                    tm("display-message", "-p", "-t", pane, "#{window_id}"),
                    "-x",
                    "118",
                    "-y",
                    "34",
                )
                time.sleep(1)
            send("/exit")
            time.sleep(0.4)
            send("Enter")
            for _ in range(18):
                if exited():
                    break
                time.sleep(0.5)
            require(exited(), "exit not confirmed")
            hints = set(
                re.findall(
                    r"(?:codex resume|agy --conversation|claude --resume)[ =]+("
                    + UUID
                    + ")",
                    screen(),
                )
            )
            if hints:
                require(
                    len(hints) == 1 and ident in (None, next(iter(hints))),
                    "exit id conflict",
                )
                ident = next(iter(hints))
            print(tool, turn, "exit verified", "id confirmed", bool(ident), flush=True)
    finally:
        try:
            if sock.exists():
                tm("kill-server")
        finally:
            if viewer:
                run(
                    [
                        "/usr/bin/osascript",
                        "-e",
                        """on run argv
set wanted to item 1 of argv
tell application id "com.googlecode.iterm2"
repeat with w in windows
repeat with t in tabs of w
repeat with s in sessions of t
if (get unique ID of s) is wanted then
tell s to close
return
end if
end repeat
end repeat
end repeat
end tell
end run""",
                        viewer,
                    ],
                    cwd,
                )


if __name__ == "__main__":
    require(sys.argv[1:] == ["--live-two-turns"], "explicit opt-in required")
    with tempfile.TemporaryDirectory(dir="/private/tmp") as d:
        failed = False
        for tool in ["codex", "claude", "agy"]:
            try:
                tui(Path(d), tool, secrets.token_hex(6).upper())
            except Exception as exc:
                failed = True
                print(tool, "STOP", type(exc).__name__, flush=True)
        sys.exit(int(failed))
