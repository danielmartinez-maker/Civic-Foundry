//! Deterministic, bounded replay audit through the native Rust city authority.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use prism_city::city::City;
use serde::Serialize;
use serde_json::Value;

const MAX_TICKS: u64 = 2_000;
const MAX_INTERVALS: u64 = 100;
const MAX_INPUT: u64 = 64 * 1024 * 1024;
const HELP: &str = "Usage: replay_audit [--save FILE] [--ticks N] [--every N]\n\
    Defaults: living city, 100 ticks, checkpoints every 10 ticks.\n\
    Limits: 1-2000 ticks, 100 checkpoint intervals, 64 MiB regular input file.\n\
    Prints deterministic JSON; exit 0 exact match, 2 divergence, 1 error.";

#[derive(Debug, PartialEq, Eq)]
struct Options {
    save: Option<PathBuf>,
    ticks: u64,
    every: u64,
}

fn options(args: impl IntoIterator<Item = OsString>) -> Result<Option<Options>, String> {
    let mut args = args.into_iter();
    let (mut save, mut ticks, mut every) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help")
                if save.is_none()
                    && ticks.is_none()
                    && every.is_none()
                    && args.next().is_none() =>
            {
                return Ok(None);
            }
            Some("--save") if save.is_none() => {
                let path = args.next().ok_or("missing --save file")?;
                if path.is_empty() || path.to_string_lossy().starts_with("--") {
                    return Err("missing --save file".into());
                }
                save = Some(PathBuf::from(path));
            }
            Some("--ticks") if ticks.is_none() => {
                ticks = Some(number(args.next(), "--ticks")?);
            }
            Some("--every") if every.is_none() => {
                every = Some(number(args.next(), "--every")?);
            }
            _ => return Err("unknown, repeated or misplaced option".into()),
        }
    }
    let ticks = ticks.unwrap_or(100);
    let every = every.unwrap_or(10);
    checkpoints(ticks, every)?;
    Ok(Some(Options { save, ticks, every }))
}

fn number(arg: Option<OsString>, name: &str) -> Result<u64, String> {
    arg.as_deref()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| format!("{name} needs an unsigned integer"))
}

fn checkpoints(ticks: u64, interval: u64) -> Result<Vec<u64>, String> {
    if ticks == 0 || ticks > MAX_TICKS || interval == 0 || interval > MAX_TICKS {
        return Err("ticks and checkpoint interval must be between 1 and 2000".into());
    }
    if ticks.div_ceil(interval) > MAX_INTERVALS {
        return Err("at most 100 checkpoint intervals are allowed".into());
    }
    let mut offsets = vec![0];
    let mut offset = 0;
    while offset < ticks {
        offset = (offset + interval).min(ticks);
        offsets.push(offset);
    }
    Ok(offsets)
}

/// Do not expose save values in the result. A JSON Pointer identifies the first
/// different member in lexicographic key order, or first different array index.
fn first_difference(left: &Value, right: &Value) -> Option<String> {
    if left == right {
        return None;
    }
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                let inner = match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => first_difference(x, y),
                    _ => Some(String::new()),
                };
                if let Some(inner) = inner {
                    let key = key.replace('~', "~0").replace('/', "~1");
                    return Some(format!("/{key}{inner}"));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for (index, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                if let Some(inner) = first_difference(x, y) {
                    return Some(format!("/{index}{inner}"));
                }
            }
            return Some(format!("/{}", a.len().min(b.len())));
        }
        _ => {}
    }
    Some(String::new())
}

fn read_save(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|_| "cannot inspect --save file")?;
    if !metadata.is_file() || metadata.len() > MAX_INPUT {
        return Err("--save must be a regular file no greater than 64 MiB".into());
    }
    let file = File::open(path).map_err(|_| "cannot open --save file")?;
    if !file
        .metadata()
        .map_err(|_| "cannot inspect open save")?
        .is_file()
    {
        return Err("--save must be a regular file".into());
    }
    let mut data = Vec::new();
    file.take(MAX_INPUT + 1)
        .read_to_end(&mut data)
        .map_err(|_| "cannot read --save file")?;
    if data.len() as u64 > MAX_INPUT {
        return Err("--save exceeds 64 MiB".into());
    }
    Ok(data)
}

fn saved(city: &City) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&city.saved()).map_err(|error| format!("cannot serialize city: {error}"))
}

fn load(bytes: &[u8]) -> Result<City, String> {
    City::load(bytes).map_err(|error| format!("cannot load city: {error:?}"))
}

/// A compact non-cryptographic diagnostic fingerprint. The comparison itself
/// uses the complete serialized bytes, never a fingerprint alone.
fn mark(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[derive(Debug, Serialize)]
struct Difference {
    phase: &'static str,
    pointer: Option<String>,
}

fn compare(a: &[u8], b: &[u8], phase: &'static str) -> Result<Option<Difference>, String> {
    if a == b {
        return Ok(None);
    }
    let a: Value = serde_json::from_slice(a).map_err(|_| "invalid serialized city")?;
    let b: Value = serde_json::from_slice(b).map_err(|_| "invalid serialized city")?;
    Ok(Some(Difference {
        phase,
        // None means byte formatting differs despite equivalent parsed JSON.
        pointer: first_difference(&a, &b),
    }))
}

#[derive(Debug, Serialize)]
struct Checkpoint {
    offset: u64,
    tick: u64,
    uninterrupted: String,
    continued: String,
    reloaded: Option<String>,
    difference: Option<Difference>,
}

#[derive(Debug, Serialize)]
struct Report {
    schema: u8,
    source: &'static str,
    start_tick: u64,
    requested_ticks: u64,
    interval: u64,
    exact: bool,
    checkpoints: Vec<Checkpoint>,
}

fn audit(mut live: City, opts: &Options) -> Result<Report, String> {
    let offsets = checkpoints(opts.ticks, opts.every)?;
    let start_tick = live.tick;
    start_tick
        .checked_add(opts.ticks)
        .ok_or("tick horizon overflows")?;
    let mut continued = load(&saved(&live)?)?;
    let mut report = Report {
        schema: 1,
        source: if opts.save.is_some() {
            "file"
        } else {
            "living"
        },
        start_tick,
        requested_ticks: opts.ticks,
        interval: opts.every,
        exact: true,
        checkpoints: Vec::with_capacity(offsets.len()),
    };
    let mut last = 0;
    for offset in offsets {
        for _ in last..offset {
            // A failed step invalidates its City. Do not continue after errors.
            live.step()
                .map_err(|error| format!("uninterrupted tick failed: {error:?}"))?;
            continued
                .step()
                .map_err(|error| format!("restored tick failed: {error:?}"))?;
        }
        let a = saved(&live)?;
        let b = saved(&continued)?;
        let mut checkpoint = Checkpoint {
            offset,
            tick: live.tick,
            uninterrupted: mark(&a),
            continued: mark(&b),
            reloaded: None,
            difference: compare(&a, &b, "continuation")?,
        };
        if checkpoint.difference.is_none() {
            continued = load(&b)?;
            let restored = saved(&continued)?;
            checkpoint.reloaded = Some(mark(&restored));
            checkpoint.difference = compare(&a, &restored, "round_trip")?;
        }
        report.exact = checkpoint.difference.is_none();
        report.checkpoints.push(checkpoint);
        if !report.exact {
            break;
        }
        last = offset;
    }
    Ok(report)
}

fn run() -> Result<ExitCode, String> {
    let Some(opts) = options(std::env::args_os().skip(1))? else {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };
    let city = match &opts.save {
        Some(path) => load(&read_save(path)?)?,
        None => City::living().map_err(|error| format!("cannot build living city: {error:?}"))?,
    };
    let report = audit(city, &opts)?;
    let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    println!("{json}");
    Ok(ExitCode::from(if report.exact { 0 } else { 2 }))
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("replay_audit: {error}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_first_difference_in_stable_escaped_path() {
        assert_eq!(
            first_difference(
                &json!({"x/y~z": [1, 2], "z": 1}),
                &json!({"x/y~z": [1, 3], "z": 2})
            ),
            Some("/x~1y~0z/1".into())
        );
        assert_eq!(
            first_difference(&json!([1]), &json!([1, 2])),
            Some("/1".into())
        );
        assert_eq!(
            first_difference(&json!({"a": null}), &json!({})),
            Some("/a".into())
        );
        assert_eq!(first_difference(&json!(null), &json!(null)), None);
        assert_eq!(
            first_difference(&json!(null), &json!(1)),
            Some(String::new())
        );
    }

    #[test]
    fn bounded_checkpoints_include_initial_and_final() {
        assert_eq!(checkpoints(51, 20).unwrap(), [0, 20, 40, 51]);
        assert_eq!(checkpoints(50, 25).unwrap(), [0, 25, 50]);
        assert!(checkpoints(2001, 20).is_err());
        assert!(checkpoints(1, 0).is_err());
        assert!(checkpoints(0, 1).is_err());
        assert!(checkpoints(101, 1).is_err());
    }

    #[test]
    fn rejects_ambiguous_invalid_options() {
        let parse = |args: &[&str]| options(args.iter().map(OsString::from));
        assert_eq!(
            parse(&[]).unwrap().unwrap(),
            Options {
                save: None,
                ticks: 100,
                every: 10
            }
        );
        assert_eq!(parse(&["--help"]).unwrap(), None);
        for bad in [
            vec!["--ticks"],
            vec!["--ticks", "-1"],
            vec!["--ticks", "1", "--ticks", "2"],
            vec!["--every", "0"],
            vec!["--save", "--ticks"],
            vec!["--help", "--ticks", "1"],
            vec!["--other"],
            vec!["--ticks", "2001"],
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn file_input_refuses_directories_and_oversize_files() {
        let path =
            std::env::temp_dir().join(format!("prism-replay-audit-{}.json", std::process::id()));
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("unique temporary file");
        file.set_len(MAX_INPUT + 1).expect("sparse file");
        let oversized = read_save(&path);
        drop(file);
        fs::remove_file(path).expect("remove fixture");
        assert!(oversized.is_err());
        assert!(read_save(Path::new(".")).is_err());
    }

    #[test]
    fn exact_comparison_distinguishes_byte_and_value_mismatch() {
        assert!(compare(b"{}", b"{}", "round_trip").unwrap().is_none());
        assert_eq!(
            compare(b"{ }", b"{}", "round_trip")
                .unwrap()
                .unwrap()
                .pointer,
            None
        );
        let mismatch = compare(br#"{"a":1}"#, br#"{"a":2}"#, "continuation")
            .unwrap()
            .unwrap();
        assert_eq!(mismatch.phase, "continuation");
        assert_eq!(mismatch.pointer, Some("/a".into()));
    }

    #[test]
    fn living_fixture_has_reproducible_report_and_inclusive_final_checkpoint() {
        let opts = Options {
            save: None,
            ticks: 11,
            every: 10,
        };
        let run = || audit(City::living().expect("a city"), &opts).expect("audit succeeds");
        let one = run();
        assert!(one.exact, "{one:?}");
        assert_eq!(
            one.checkpoints.iter().map(|c| c.offset).collect::<Vec<_>>(),
            [0, 10, 11]
        );
        assert_eq!(
            serde_json::to_vec(&one).unwrap(),
            serde_json::to_vec(&run()).unwrap()
        );
    }
}
