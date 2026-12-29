//! `aldente [TARGET]` (also `aldente serve [TARGET]`): indexes the target with
//! Leña and shows the result in the local GUI on 127.0.0.1 (D17).

use aldente_model::{Envelope, ErrorCode, ExitCode, ServeInfo};
use aldente_server::{AppState, Repository, new_token, open_browser, run as serve};
use clap::Args;

use crate::commands::indexed;
use crate::commands::target::{Failure, TargetArgs, open};
use crate::output::{fail, print_json};

/// Arguments for `aldente serve`.
#[derive(Debug, Args)]
pub struct ServeArgs {
    #[command(flatten)]
    target: TargetArgs,
    /// Port on 127.0.0.1; 0 picks a free one.
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Do not open the browser.
    #[arg(long)]
    no_open: bool,
}

/// The envelope `schema` tag for this command's output.
const TAG: &str = "serve";

/// Indexes the target, starts the server, prints the URL (with the session
/// token), opens the browser unless `--no-open`, and serves until Ctrl-C.
///
/// Example: `aldente serve --no-open .` prints `http://127.0.0.1:41733/?token=…`.
pub fn run(args: &ServeArgs, json: bool) -> anyhow::Result<ExitCode> {
    let repository = match open_target(&args.target) {
        Ok(r) => r,
        Err(f) => return fail(TAG, &f, json),
    };
    let timings = args.target.timings;
    let info = repository.info.clone();
    let no_open = args.no_open;
    let result = serve(
        move |port| AppState {
            repository,
            token: new_token(),
            port,
            timings,
        },
        args.port,
        |url| {
            let port = url
                .trim_start_matches("http://127.0.0.1:")
                .split('/')
                .next()
                .and_then(|p| p.parse().ok())
                .unwrap_or(0);
            if json {
                let _ = print_json(&Envelope::success(
                    TAG,
                    Some(info.clone()),
                    ServeInfo {
                        url: url.to_owned(),
                        port,
                    },
                ));
            } else {
                println!("{url}");
            }
            eprintln!("aldente: serving on 127.0.0.1 only; press Ctrl-C to stop");
            if !no_open && let Err(e) = open_browser(url) {
                eprintln!("aldente: could not open a browser ({e}); open the URL above");
            }
        },
    );
    match result {
        Ok(()) => Ok(ExitCode::Success),
        Err(e) => fail(
            TAG,
            &Failure::new(ErrorCode::Usage, format!("cannot serve: {e}")),
            json,
        ),
    }
}

/// Opens the target and has Leña index it, unless its files are unchanged.
///
/// Example: `open_target(&args)` on poly-mini gives Leña's graph of it.
fn open_target(target: &TargetArgs) -> Result<Repository, Failure> {
    let started = std::time::Instant::now();
    let repository = indexed::load(open(target)?)?;
    if target.timings {
        eprintln!(
            "timing index-and-read {:.3}s",
            started.elapsed().as_secs_f64()
        );
    }
    Ok(repository)
}
