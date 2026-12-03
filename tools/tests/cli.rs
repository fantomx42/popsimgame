use std::process::Command;

fn tools_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tools"))
}

#[test]
fn default_run_exits_zero() {
    let out = tools_bin().output().unwrap();
    assert!(
        out.status.success(),
        "default run should exit 0, got {:?}\nstdout: {}\nstderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn json_flag_produces_valid_json() {
    let out = tools_bin().arg("--json").output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let mut tmp = std::env::temp_dir();
    tmp.push("tools_report_test.json");
    std::fs::write(&tmp, &stdout).unwrap();
    let check = Command::new("python3")
        .args(["-m", "json.tool"])
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "python3 -m json.tool rejected the report:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn help_flag_exits_zero() {
    let out = tools_bin().arg("--help").output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Usage: tools"));
}

#[test]
fn out_flag_writes_report_file() {
    let mut tmp = std::env::temp_dir();
    tmp.push("tools_report_out_test.txt");
    let _ = std::fs::remove_file(&tmp);
    let out = tools_bin()
        .args(["--out"])
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(out.status.success(), "--out run failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(tmp.exists());
    let contents = std::fs::read_to_string(&tmp).unwrap();
    assert!(contents.contains("Simulated") || contents.contains("seed"));
    let _ = std::fs::remove_file(&tmp);
}
