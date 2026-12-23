//! Makes the pictures that the map shows, from models and paint that are defined here.
//!
//! Blender only turns models into pictures: `blender.py` hands them over. It needs Python with
//! `pip install bpy`. The game does not need either, as the pictures are in the repository.
//! From `engine/prism`:
//!
//! ```text
//! cargo run --release -p prism-art -- --python <path> [--jobs <count>] [<sheet>...]
//! ```

mod cars;
mod chance;
mod color;
mod ground;
mod homes;
mod job;
mod kits;
mod paint;
mod plants;
mod scene;
mod shops;
mod yard;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, thread};

use prism_game::scene::art::{Catalog, Sheet};

const SHEETS: [Sheet; 8] = [
    Sheet::Ground,
    Sheet::Streets,
    Sheet::Homes,
    Sheet::Shops,
    Sheet::Flora,
    Sheet::Cars,
    Sheet::Lots,
    Sheet::Shadows,
];

struct Options {
    python: PathBuf,
    jobs: usize,
    sheets: Vec<Sheet>,
}

fn options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        python: "python3".into(),
        jobs: thread::available_parallelism()?.get(),
        sheets: Vec::new(),
    };
    let mut words = env::args().skip(1);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--python" => options.python = value()?.into(),
            "--jobs" => options.jobs = value()?.parse::<usize>()?.max(1),
            name => {
                let sheet = SHEETS.into_iter().find(|it| it.name() == name);
                options
                    .sheets
                    .push(sheet.ok_or(format!("there is no sheet {name}"))?);
            }
        }
    }
    if options.sheets.is_empty() {
        options.sheets = SHEETS.to_vec();
    }
    Ok(options)
}

/// Runs Blender's side a few times at once, each with its share of the jobs.
fn render(options: &Options, catalog: &Catalog, folder: &Path) -> Result<(), Box<dyn Error>> {
    let mut shares = vec![Vec::new(); options.jobs];
    let mut count = 0;
    for model in job::models(catalog) {
        let shots = job::shots(&model, &options.sheets);
        if !shots.is_empty() {
            let file = folder.join(format!("{count}.json"));
            job::write(&model.build(), &shots, folder, &file)?;
            shares[count % options.jobs].push(file);
            count += 1;
        }
    }
    println!("{count} models to render");
    let mut running = Vec::new();
    for files in shares.iter().filter(|it| !it.is_empty()) {
        let mut command = hook(options);
        command.arg("render").args(files);
        running.push(command.spawn()?);
    }
    let mut is_fine = true;
    for mut child in running {
        is_fine &= child.wait()?.success();
    }
    if is_fine {
        Ok(())
    } else {
        Err("Blender failed".into())
    }
}

fn hook(options: &Options) -> Command {
    let mut command = Command::new(&options.python);
    command.arg(concat!(env!("CARGO_MANIFEST_DIR"), "/blender.py"));
    command
}

fn run() -> Result<(), Box<dyn Error>> {
    let (options, catalog) = (options()?, Catalog::new());
    let output = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../assets/rendered"
    ));
    fs::create_dir_all(output)?;
    let folder = env::temp_dir().join(format!("prism-art-{}", std::process::id()));
    fs::create_dir(&folder)?;
    let result = make(&options, &catalog, &folder, output);
    fs::remove_dir_all(&folder)?;
    result
}

fn make(
    options: &Options,
    catalog: &Catalog,
    folder: &Path,
    output: &Path,
) -> Result<(), Box<dyn Error>> {
    render(options, catalog, folder)?;
    let mut command = hook(options);
    command.arg("save");
    for &sheet in &options.sheets {
        let packed = folder.join(sheet.name());
        paint::pack(catalog, sheet, folder, &packed)?;
        command.arg(packed);
        command.arg(output.join(format!("{}.png", sheet.name())));
    }
    if command.status()?.success() {
        Ok(())
    } else {
        Err("the sheets were not saved".into())
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
