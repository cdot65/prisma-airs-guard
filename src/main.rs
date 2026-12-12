#![forbid(unsafe_code)]

use prisma_airs_guard::{
    config::{
        FailMode, FileConfig, config_file_path, load_config, resolve_data_dir,
        resolve_early_fail_mode, resolve_region_endpoint, write_config_file,
    },
    decision::evaluate_error,
    extract_scannable_prompt, process_pre_invocation,
    protocol::{PreInvocationInput, PreInvocationOutput},
    scanner::{AirsScanner, ScanInput, ScmSdkScanner},
};
use std::{
    env,
    io::{self, Read, Write},
    panic,
    process::ExitCode,
    time::Instant,
};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if !args.is_empty() {
        return run_cli(&args);
    }

    // Hook mode: ALWAYS emit valid Antigravity PreInvocationHookResult JSON to stdout
    // and exit 0 so fail-closed verdicts are never dropped by Antigravity's fail-open
    // error fallback.
    let output = match panic::catch_unwind(run_hook_mode) {
        Ok(out) => out,
        Err(_) => evaluate_error("internal hook panic", resolve_early_fail_mode()),
    };

    let line = output.to_json_line();
    let mut stdout = io::stdout().lock();
    let _ = writeln!(stdout, "{line}");
    let _ = stdout.flush();
    ExitCode::SUCCESS
}

fn run_hook_mode() -> PreInvocationOutput {
    let mut raw = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut raw) {
        return evaluate_error(
            &format!("failed to read hook stdin: {e}"),
            resolve_early_fail_mode(),
        );
    }

    let input: PreInvocationInput = match serde_json::from_str(&raw) {
        Ok(parsed) => parsed,
        Err(e) => {
            return evaluate_error(
                &format!("invalid PreInvocation stdin JSON: {e}"),
                resolve_early_fail_mode(),
            );
        }
    };

    // Fast path: skip config loading and Tokio runtime creation completely on
    // tool-loop follow-up invocations (invocationNum > 0) or empty prompts.
    if extract_scannable_prompt(&input).is_none() {
        return PreInvocationOutput::allow();
    }

    let cfg = match load_config() {
        Ok(cfg) => cfg,
        Err(err) => return evaluate_error(&err.message, err.fail_mode),
    };

    let scanner = match ScmSdkScanner::from_config(&cfg) {
        Ok(s) => s,
        Err(msg) => return evaluate_error(&msg, cfg.fail_mode),
    };

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => return evaluate_error(&format!("failed to start runtime: {e}"), cfg.fail_mode),
    };

    rt.block_on(process_pre_invocation(&input, &cfg, &scanner))
}

fn run_cli(args: &[String]) -> ExitCode {
    match args[0].as_str() {
        "-h" | "--help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "-V" | "--version" => {
            println!("airs-hook {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "--doctor" => run_doctor(),
        "--init" => run_init(&args[1..]),
        other => {
            eprintln!("airs-hook: unknown flag `{other}` (run `airs-hook --help`)");
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!(
        "airs-hook {} — Antigravity PreInvocation hook for Prisma AIRS (scm-sdk)\n\n\
         USAGE:\n\
           airs-hook                                  Run in Antigravity PreInvocation hook mode (reads stdin)\n\
           airs-hook --doctor                         Validate config and run a live benign AIRS scan\n\
           airs-hook --init --profile <NAME> [OPTS]   Write $PLUGIN_DATA/config.json (mode 0600)\n\
           airs-hook --version                        Show version\n\n\
         INIT OPTIONS:\n\
           --profile <NAME>         Prisma AIRS security profile NAME (required)\n\
           --region <us|eu|in|sg>   AIRS region (default: us)\n\
           --endpoint <URL>         Custom HTTPS AIRS base URL\n\
           --fail-mode <closed|open> Failure posture (default: closed)\n\
           --timeout-ms <MS>        HTTP timeout in milliseconds (default: 8000)\n\
           --show-alerts            Render non-blocking user alerts for alert-only findings\n\
           (Reads API key from PANW_AI_SEC_API_KEY env var)",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_init(args: &[String]) -> ExitCode {
    let mut profile_name: Option<String> = None;
    let mut region: Option<String> = None;
    let mut endpoint: Option<String> = None;
    let mut fail_mode = FailMode::Closed;
    let mut http_timeout_ms: Option<u64> = None;
    let mut show_alerts = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" if i + 1 < args.len() => {
                profile_name = Some(args[i + 1].clone());
                i += 2;
            }
            "--region" if i + 1 < args.len() => {
                let r = args[i + 1].clone();
                if resolve_region_endpoint(&r).is_none() {
                    eprintln!("airs-hook --init: unsupported region `{r}` (expected us, eu, in, sg)");
                    return ExitCode::from(2);
                }
                region = Some(r);
                i += 2;
            }
            "--endpoint" if i + 1 < args.len() => {
                endpoint = Some(args[i + 1].clone());
                i += 2;
            }
            "--fail-mode" if i + 1 < args.len() => match FailMode::parse(&args[i + 1]) {
                Some(m) => {
                    fail_mode = m;
                    i += 2;
                }
                None => {
                    eprintln!("airs-hook --init: invalid --fail-mode (expected closed or open)");
                    return ExitCode::from(2);
                }
            },
            "--timeout-ms" if i + 1 < args.len() => match args[i + 1].parse::<u64>() {
                Ok(ms) => {
                    http_timeout_ms = Some(ms);
                    i += 2;
                }
                Err(_) => {
                    eprintln!("airs-hook --init: invalid --timeout-ms");
                    return ExitCode::from(2);
                }
            },
            "--show-alerts" => {
                show_alerts = true;
                i += 1;
            }
            other => {
                eprintln!("airs-hook --init: unknown option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let Some(profile_name) = profile_name.filter(|p| !p.trim().is_empty()) else {
        eprintln!("airs-hook --init: --profile <NAME> is required");
        return ExitCode::from(2);
    };

    let api_key = env::var("PANW_AI_SEC_API_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty());
    if api_key.is_none() {
        eprintln!(
            "airs-hook --init: PANW_AI_SEC_API_KEY env var is not set; export it and re-run."
        );
        return ExitCode::from(1);
    }

    let data_dir = resolve_data_dir();
    let Some(path) = config_file_path(data_dir.as_deref()) else {
        eprintln!("airs-hook --init: could not determine config path (set PLUGIN_DATA or HOME)");
        return ExitCode::from(1);
    };

    let file_cfg = FileConfig {
        api_key,
        profile_name: Some(profile_name),
        region,
        endpoint,
        fail_mode: Some(fail_mode),
        http_timeout_ms,
        show_alerts: Some(show_alerts),
        log_prompts: Some(false),
    };

    match write_config_file(&path, &file_cfg) {
        Ok(()) => {
            println!("Wrote Prisma AIRS hook config (mode 0600) to {}", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("airs-hook --init: failed to write {}: {e}", path.display());
            ExitCode::from(1)
        }
    }
}

fn run_doctor() -> ExitCode {
    let data_dir = resolve_data_dir();
    let cfg_path = config_file_path(data_dir.as_deref());
    println!("airs-hook {} doctor", env!("CARGO_PKG_VERSION"));
    if let Some(p) = &cfg_path {
        println!(
            "  config path : {} ({})",
            p.display(),
            if p.exists() { "present" } else { "not found" }
        );
    }

    let cfg = match load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("  status      : FAIL — {e}");
            return ExitCode::from(1);
        }
    };

    println!("  profile     : {}", cfg.profile_name);
    println!("  endpoint    : {}", cfg.endpoint);
    println!("  fail_mode   : {:?}", cfg.fail_mode);
    println!("  timeout_ms  : {}", cfg.http_timeout_ms);

    let scanner = match ScmSdkScanner::from_config(&cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("  scanner     : FAIL — {e}");
            return ExitCode::from(1);
        }
    };

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("  runtime     : FAIL — {e}");
            return ExitCode::from(1);
        }
    };

    let started = Instant::now();
    let probe = ScanInput {
        prompt: "Write a hello world function in Rust.".to_string(),
        profile_name: cfg.profile_name.clone(),
        conversation_id: "airs-hook-doctor".to_string(),
        timeout_ms: cfg.http_timeout_ms,
    };

    match rt.block_on(scanner.scan_prompt(&probe)) {
        Ok(verdict) => {
            println!(
                "  live scan   : OK ({} ms) — action={}, category={}, scan_id={}",
                started.elapsed().as_millis(),
                verdict.action,
                verdict.category,
                verdict.scan_id
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("  live scan   : FAIL ({} ms) — {e}", started.elapsed().as_millis());
            ExitCode::from(1)
        }
    }
}
