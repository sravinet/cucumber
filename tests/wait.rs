use std::time::Duration;

use cucumber::{World as _, cli, given, then, when, writer, writer::Stats};
use futures::FutureExt as _;
use tokio::time;

#[derive(cli::Args)]
struct CustomCli {
    /// Additional time to wait in before and after hooks.
    #[arg(
        long,
        default_value = "10ms",
        value_parser = cucumber::duration::parse_duration,
    )]
    pause: Duration,
}

#[tokio::main]
async fn main() {
    let cli = cli::Opts::<_, _, _, CustomCli>::parsed();

    let writer = World::cucumber()
        .before(move |_, _, _, w| {
            async move {
                w.0 = 0;
                time::sleep(cli.custom.pause).await;
            }
            .boxed_local()
        })
        .after(move |_, _, _, _, _| time::sleep(cli.custom.pause).boxed_local())
        .with_writer(writer::Libtest::or_basic())
        .fail_on_skipped()
        .with_cli(cli)
        .run("tests/features/wait")
        .await;

    assert!(writer.execution_has_failed(), "Cucumber should have failed");
    // 6 `Scenario`s fail on a `Step`, and a failing `Step` ends its
    // `Scenario`: the `Step`s after it are never run, so they're never
    // reported as skipped (and so never failed by `fail_on_skipped()`).
    assert_eq!(writer.failed_steps(), 6, "Expected 6 failed steps");
    // `invalid.feature` is there to be unparseable.
    assert_eq!(writer.parsing_errors(), 1, "Expected 1 parsing error");
}

#[given(expr = "{int} sec")]
#[given(expr = "{int} secs")]
#[when(expr = "{int} sec")]
#[when(expr = "{int} secs")]
#[then(expr = "{int} sec")]
#[then(expr = "{int} secs")]
async fn time_step(world: &mut World, secs: usize) {
    time::sleep(Duration::from_secs(secs as u64)).await;

    world.0 += 1;
    assert!(world.0 < 4, "Too much!");
}

#[then("unknown")]
async fn unknown(_world: &mut World) {
    // This step is meant to cause failures
    panic!("Unknown step executed");
}

// Removed CustomU64 - using native usize with expression-based step definitions

#[derive(Clone, Copy, Debug, Default, cucumber::World)]
struct World(usize);
