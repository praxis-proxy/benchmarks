//! Benchmark orchestration: runs selected benchmarks across
//! proxies and assembles the final report.

use praxis_proxy_benchmarks::{report::BenchmarkReport, result::ScenarioResults, runner::Runner};

use super::{cli::Args, compare, proxy, report, resolve};

// -----------------------------------------------------------------------------
// Orchestration
// -----------------------------------------------------------------------------

/// Run all selected benchmarks and emit the report.
pub(crate) async fn run_benchmarks(args: Args) {
    let proxy_names = resolve::resolve_proxy_names(&args.proxies);
    let workloads = resolve::resolve_workloads(&args);
    let scenarios = resolve::build_scenarios(&args, &workloads);
    let praxis_image = resolve_praxis_image(&args);

    let all_results = run_all_scenarios(&proxy_names, &scenarios, &args, &praxis_image).await;

    if all_results.is_empty() {
        eprintln!("all benchmark scenarios failed; no results collected");
        std::process::exit(1);
    }

    let bench_report = build_report(all_results, &proxy_names, &scenarios, args.threshold);
    let output_path = resolve_output_path(args.output, &bench_report.timestamp);
    report::write_report(&bench_report, &output_path, &args.format);
    println!("Report written to {output_path}");
}

/// Resolve the Praxis Docker image under test.
///
/// The image is supplied by the operator (`--image`), defaulting to the
/// published Praxis image. This tool never builds Praxis from source; it
/// benchmarks whatever image it is given.
fn resolve_praxis_image(args: &Args) -> String {
    tracing::info!(image = args.image.as_str(), "using praxis image under test");
    args.image.clone()
}

/// Execute all scenarios across all proxies.
async fn run_all_scenarios(
    proxy_names: &[String],
    scenarios: &[praxis_proxy_benchmarks::scenario::Scenario],
    args: &Args,
    praxis_image: &str,
) -> Vec<ScenarioResults> {
    let mut all_results = Vec::new();
    for proxy_name in proxy_names {
        let proxy_cfg = proxy::build_proxy_config(proxy_name, args, praxis_image);
        for scenario in scenarios {
            let runner = Runner::new(scenario.clone()).with_raw_report(args.include_raw_report);
            tracing::info!(
                proxy = proxy_name.as_str(),
                scenario = scenario.name.as_str(),
                "running benchmark"
            );
            match runner.run(proxy_cfg.as_ref()).await {
                Ok(results) => all_results.push(results),
                Err(e) => {
                    tracing::error!(proxy = proxy_name.as_str(), scenario = scenario.name.as_str(), error = %e, "benchmark failed");
                },
            }
        }
    }
    all_results
}

/// Assemble the final [`BenchmarkReport`] from collected results.
///
/// [`BenchmarkReport`]: praxis_proxy_benchmarks::report::BenchmarkReport
fn build_report(
    results: Vec<ScenarioResults>,
    proxy_names: &[String],
    scenarios: &[praxis_proxy_benchmarks::scenario::Scenario],
    threshold: f64,
) -> BenchmarkReport {
    let comparisons = compare::compute_comparisons(&results, proxy_names, threshold);
    let settings = praxis_proxy_benchmarks::scenario::settings_map(scenarios);
    BenchmarkReport {
        timestamp: praxis_proxy_benchmarks::report::utc_timestamp(),
        commit: praxis_proxy_benchmarks::net::detect_commit(),
        proxies: proxy_names.to_vec(),
        settings,
        results,
        comparisons,
    }
}

/// Resolve the output file path, generating a timestamped
/// default if none was provided.
fn resolve_output_path(explicit: Option<String>, timestamp: &str) -> String {
    explicit.unwrap_or_else(|| {
        let ts = timestamp
            .chars()
            .take_while(|ch| !matches!(ch, '.' | '+'))
            .filter(|ch| !matches!(ch, '-' | ':'))
            .map(|ch| if ch == 'T' { '-' } else { ch })
            .collect::<String>();
        let dir = "target/criterion";
        std::fs::create_dir_all(dir).ok();
        format!("{dir}/benchmark-results-{ts}.yaml")
    })
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[test]
    fn build_report_uses_utc() {
        let report = build_report(Vec::new(), &[], &[], 0.05);
        assert!(
            report.timestamp.ends_with("+00:00"),
            "report timestamp should include the UTC offset, got {}",
            report.timestamp
        );
    }

    #[test]
    fn resolve_praxis_image_returns_the_configured_image() {
        let args = Args::parse_from(["praxis-bench", "--image", "ghcr.io/example/praxis:testtag"]);
        assert_eq!(
            resolve_praxis_image(&args),
            "ghcr.io/example/praxis:testtag",
            "the image under test must be the operator-supplied --image value"
        );
    }

    #[test]
    fn resolve_output_path_honours_explicit_value() {
        assert_eq!(
            resolve_output_path(Some("results/out.yaml".to_owned()), "2026-01-01T00:00:00+00:00"),
            "results/out.yaml",
            "an explicit output path must be used verbatim"
        );
    }

    #[test]
    fn resolve_output_path_generates_default_when_absent() {
        for timestamp in ["2026-01-02T03:04:05+00:00", "2026-01-02T03:04:05.123456789+00:00"] {
            assert_eq!(
                resolve_output_path(None, timestamp),
                "target/criterion/benchmark-results-20260102-030405.yaml",
                "the default filename should use the report's UTC date and whole seconds"
            );
        }
    }
}
