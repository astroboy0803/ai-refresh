use std::{env, fs, io, thread, time::Duration};
fn main() {
    let cwd = env::current_dir().unwrap();
    let case = fs::read_to_string("scenario").unwrap();
    let native = case.starts_with("native");
    let image = env::current_exe().unwrap().canonicalize().unwrap();
    let version = if native {
        image.file_name().unwrap().to_str().unwrap()
    } else if env::current_exe()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(cwd.join("old"))
    {
        "1.0.0"
    } else {
        "2.0.0"
    };
    let args: Vec<String> = env::args().skip(1).collect();
    if args == ["--version"] {
        println!("{version}");
        return;
    }
    if case == "caller" {
        assert!(std::process::Command::new("./probe")
            .args(["--ignored", "--exact", "isolated_terminals"])
            .env("LAB_PROBE", "direct")
            .status()
            .unwrap()
            .success());
    }
    if version == "2.0.0" && case == "rollback" {
        return;
    }
    let tool = env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    if native {
        use std::os::unix::process::CommandExt;
        let pid = std::process::id();
        let id = if version == "2.1.351" && case == "native-conflict" {
            "12345678-1234-1234-1234-123456789abd"
        } else {
            "12345678-1234-1234-1234-123456789abc"
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        fs::create_dir_all(".claude/sessions").unwrap();
        fs::write(
            format!(".claude/sessions/{pid}.json"),
            format!(
                r#"{{"pid":{pid},"cwd":"{}","sessionId":"{id}","startedAt":{stamp}}}"#,
                cwd.display()
            ),
        )
        .unwrap();
        println!(
            "─────────\n❯\n─────────\n{}",
            if version == "2.1.288" {
                "Update installed · /restart to apply"
            } else {
                "? for shortcuts"
            }
        );
        fs::write("started", version).unwrap();
        for line in io::stdin().lines() {
            let input = line.unwrap();
            use std::io::Write;
            writeln!(
                fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open("events")
                    .unwrap(),
                "{input}"
            )
            .unwrap();
            if input == "/restart" && version == "2.1.288" {
                panic!("{}", std::process::Command::new(cwd.join("claude")).exec());
            }
        }
        return;
    }
    let prompt = match tool.as_str() {
        "codex" => "› Ask Codex to do anything\nGPT-5.4 high\n← for agents · ? for shortcuts",
        "agy" => ">\n─────────\n? for shortcuts auto · Gemini 3 Pro",
        "claude" => "❯\n─────────\n? for shortcuts",
        _ => panic!(),
    };
    fs::write("started", version).unwrap();
    match case.as_str() {
        "draft" => println!("› draft"),
        "approval" => println!("Allow this command?\n{prompt}"),
        "wait" if version == "1.0.0" => {
            println!("working");
            while !cwd.join("ready").exists() {
                thread::sleep(Duration::from_millis(50))
            }
            println!("\x1b[2J\x1b[H{prompt}")
        }
        _ => println!("{prompt}"),
    }
    fs::write("started", version).unwrap();
    for line in io::stdin().lines() {
        if line.unwrap() == "/exit" {
            fs::write("exited", version).unwrap();
            return;
        }
    }
}
