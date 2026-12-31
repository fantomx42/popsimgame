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
    let out = tools_bin().args(["--out"]).arg(&tmp).output().unwrap();
    assert!(
        out.status.success(),
        "--out run failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(tmp.exists());
    let contents = std::fs::read_to_string(&tmp).unwrap();
    assert!(contents.contains("Simulated") || contents.contains("seed"));
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn report_shows_governance_divergence() {
    let out = tools_bin().output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let start = stdout
        .find("Governance (")
        .unwrap_or_else(|| panic!("report must print a governance section:\n{stdout}"));
    let end = stdout.find("\nViolations").unwrap_or(stdout.len());
    let section = &stdout[start..end];
    // Form divergence under stress is a sim-core concern (the dual-run
    // acceptance test); by design a well-governed default world stays calm,
    // so the CLI test pins report structure and legitimacy divergence.
    // Which form the founding camps settle into is an emergent snapshot of
    // the seeded run — it shifts as the god-player features change piety
    // dynamics — so assert that *some* governance form is shown, not one
    // specific brittle snapshot.
    const FORMS: [&str; 5] = [
        "Elder Council",
        "Shaman-Theocracy",
        "War Chief",
        "Camp Confederation",
        "Household Autonomy",
    ];
    assert!(
        FORMS.iter().any(|f| section.contains(*f)),
        "governance section must show at least one governance form:\n{section}"
    );
    let values: Vec<String> = section
        .lines()
        .filter(|l| l.contains("legitimacy"))
        .filter_map(|l| {
            l.split("legitimacy ")
                .nth(1)
                .map(|r| r.split('|').next().unwrap().trim().to_string())
        })
        .collect();
    assert!(
        values.len() >= 2,
        "governance section must list the camps:\n{section}"
    );
    assert!(
        values.iter().any(|v| v != &values[0]),
        "legitimacy must diverge across camps: {values:?}"
    );
    assert!(
        stdout.contains("Governance changes ("),
        "report must print the governance-change log:\n{stdout}"
    );
}

#[test]
fn same_seed_produces_byte_identical_json() {
    let a = tools_bin().args(["--json"]).output().unwrap();
    let b = tools_bin().args(["--json"]).output().unwrap();
    assert!(
        a.status.success(),
        "{:?} {}",
        a.status,
        String::from_utf8_lossy(&a.stderr)
    );
    assert!(
        b.status.success(),
        "{:?} {}",
        b.status,
        String::from_utf8_lossy(&b.stderr)
    );
    // Wall-clock timing fields legitimately differ between runs; everything
    // the simulation produced must be byte-identical for the same seed.
    let strip = |json: &[u8]| -> String {
        let text = String::from_utf8_lossy(json);
        match text.find("\"era\":") {
            Some(idx) => text[idx..].to_string(),
            None => text.to_string(),
        }
    };
    assert_eq!(
        strip(&a.stdout),
        strip(&b.stdout),
        "same seed must produce identical simulation output"
    );
}

#[test]
fn report_includes_legacy_section() {
    let out = tools_bin().output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Legacy ("),
        "report must carry the cultural-legacy section"
    );
}

#[test]
fn whisper_is_refused_before_organized_faith() {
    let out = tools_bin()
        .arg("--whisper")
        .arg("honor:1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    // The god is unseen until believed (goals.md "Player role"): a whisper
    // reaches a camp only through the seer of a camp with organized faith.
    // Whispers are applied at hour 0, before any camp has reached organized
    // religion, so the god is silent everywhere and the budget stays unspent.
    assert!(
        stdout.contains("Whispers (0 spent):"),
        "the god must be silent before organized faith:\n{stdout}"
    );
}

#[test]
fn unknown_whisper_kind_is_a_usage_error() {
    let out = tools_bin()
        .arg("--whisper")
        .arg("magic:1")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("unknown whisper kind"),
        "bad whisper kind must be a usage error"
    );
}

#[test]
fn whispers_keep_runs_reproducible() {
    let a = tools_bin()
        .arg("--whisper")
        .arg("counsel:1")
        .arg("--json")
        .output()
        .unwrap();
    let b = tools_bin()
        .arg("--whisper")
        .arg("counsel:1")
        .arg("--json")
        .output()
        .unwrap();
    assert!(a.status.success() && b.status.success());
    // Timing fields vary run to run; everything else must be byte-identical.
    fn strip_timing(json: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(json).into_owned();
        let mut out = String::with_capacity(text.len());
        for line in text.lines() {
            if line.contains("ticks_per_sec") || line.contains("elapsed_secs") {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out.into_bytes()
    }
    assert_eq!(
        strip_timing(&a.stdout),
        strip_timing(&b.stdout),
        "same whispers must produce identical reports (minus timing)"
    );
}

#[test]
fn hours_flag_and_progress_heartbeat() {
    let out = tools_bin()
        .arg("--hours")
        .arg("720")
        .arg("--progress")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("pop"),
        "progress heartbeat must report population"
    );
}

#[test]
fn absurd_run_length_is_refused() {
    let out = tools_bin()
        .arg("--hours")
        .arg("200000000000")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("day counter"),
        "runs past the day counter must be refused"
    );
}
