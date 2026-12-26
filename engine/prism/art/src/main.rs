//! Makes the pictures that the map shows, from models and paint that are defined here.
//!
//! Blender only turns models into pictures: `blender.py` hands them over. It needs Python with
//! `pip install bpy`. The game does not need either, as the pictures are in the repository.
//! From `engine/prism`:
//!
//! ```text
//! cargo run --release -p prism-art -- --python <path> [--jobs <count>] [<sheet>...]
//! ```
//!
//! With `--preview <file>`, the words after it are parts of the names of models, such as
//! `res_mid`, which are then shown in one picture instead. With `--only-dyes`, it only makes
//! the sheets that say what can be dyed. Afterwards, `--heights` writes how high all buildings
//! on the finished sheets are.

mod blocks;
mod cars;
mod chance;
mod color;
mod designs;
mod flats;
mod ground;
mod homes;
mod industry;
mod job;
mod kits;
mod landmarks;
mod nature;
mod offices;
mod paint;
mod people;
mod plants;
mod power_parks;
mod public;
mod scene;
mod shops;
mod sites;
mod traffic;
mod yard;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs, thread};

use prism_game::scene::art::{Catalog, Sheet};

use crate::job::{Layer, Model};

const SHEETS: [Sheet; 32] = [
    Sheet::Ground,
    Sheet::Streets,
    Sheet::Homes,
    Sheet::Shops,
    Sheet::Flora,
    Sheet::Cars,
    Sheet::Lots,
    Sheet::Shadows,
    Sheet::Midrise,
    Sheet::Workshops,
    Sheet::Factories,
    Sheet::Towers,
    Sheet::Offices,
    Sheet::Public,
    Sheet::Sites,
    Sheet::Yards,
    Sheet::Shades,
    Sheet::Traffic,
    Sheet::Fleet,
    Sheet::People,
    Sheet::MoreHomes,
    Sheet::MoreShops,
    Sheet::MoreMidrise,
    Sheet::MoreWorkshops,
    Sheet::MoreFactories,
    Sheet::MoreTowers,
    Sheet::MoreOffices,
    Sheet::MoreLots,
    Sheet::MoreShades,
    Sheet::Avenues,
    Sheet::Nature,
    Sheet::Landmarks,
];

struct Options {
    python: PathBuf,
    jobs: usize,
    sheets: Vec<Sheet>,
    /// Where to show some models instead of making sheets, and which.
    preview: Option<PathBuf>,
    models: Vec<Model>,
    only_dyes: bool,
    heights: bool,
}

fn options(catalog: &Catalog) -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        python: "python3".into(),
        jobs: thread::available_parallelism()?.get(),
        sheets: Vec::new(),
        preview: None,
        models: job::models(catalog),
        only_dyes: false,
        heights: false,
    };
    let mut names = Vec::new();
    let mut words = env::args().skip(1);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--python" => options.python = value()?.into(),
            "--jobs" => options.jobs = value()?.parse::<usize>()?.max(1),
            "--preview" => options.preview = Some(value()?.into()),
            "--only-dyes" => options.only_dyes = true,
            "--heights" => options.heights = true,
            _ => names.push(word),
        }
    }
    if options.preview.is_some() {
        options.sheets = Sheet::ALL.to_vec();
        options.models.retain(|model| {
            let name = format!("{}_v{:02}", model.name, model.style + 1);
            names.iter().any(|it| name.contains(it))
        });
    } else {
        for name in names {
            let sheet = SHEETS.into_iter().find(|it| it.name() == name);
            options
                .sheets
                .push(sheet.ok_or(format!("there is no sheet {name}"))?);
        }
    }
    if options.sheets.is_empty() {
        options.sheets = SHEETS.to_vec();
    }
    Ok(options)
}

/// Runs Blender's side a few times at once, each with its share of the jobs.
fn render(options: &Options, folder: &Path) -> Result<(), Box<dyn Error>> {
    let mut shares = vec![Vec::new(); options.jobs];
    let mut count = 0;
    for model in &options.models {
        let mut shots = job::shots(model, &options.sheets, options.preview.is_some());
        if options.preview.is_some() {
            // Two sides say enough.
            shots.retain(|it| paint::is_previewed(model, it));
        }
        shots.retain(|it| !options.only_dyes || it.layer == Layer::Dyes);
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
    let catalog = Catalog::rich();
    let options = options(&catalog)?;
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
    if options.heights {
        return measure(options, catalog, folder, output);
    }
    render(options, folder)?;
    let mut command = hook(options);
    command.arg("save");
    if let Some(file) = &options.preview {
        let packed = folder.join("preview");
        paint::preview(&options.models, folder, &packed)?;
        command.args([&packed, file]);
        return finish(command);
    }
    for &sheet in &options.sheets {
        if !options.only_dyes {
            let packed = folder.join(sheet.name());
            paint::pack(catalog, sheet, folder, &packed)?;
            command.arg(packed);
            command.arg(output.join(format!("{}.png", sheet.name())));
        }
        if let Some(name) = sheet.dyes() {
            let packed = folder.join(name);
            paint::pack_dyes(catalog, sheet, folder, &packed)?;
            command.arg(packed);
            command.arg(output.join(format!("{name}.png")));
        }
    }
    finish(command)
}

/// Writes how high buildings are for the map, which lets them grow.
fn measure(
    options: &Options,
    catalog: &Catalog,
    folder: &Path,
    output: &Path,
) -> Result<(), Box<dyn Error>> {
    let sheets: Vec<_> = SHEETS.into_iter().filter(|it| it.has_buildings()).collect();
    let mut command = hook(options);
    command.arg("load");
    for sheet in &sheets {
        command.arg(output.join(format!("{}.png", sheet.name())));
        command.arg(folder.join(sheet.name()));
    }
    finish(command)?;
    let mut text = String::new();
    for sheet in sheets {
        let heights = paint::heights(catalog, sheet, &folder.join(sheet.name()))?;
        let heights: Vec<_> = heights.iter().map(ToString::to_string).collect();
        text += &format!("{} {}\n", sheet.name(), heights.join(" "));
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../game/src/scene/heights.txt");
    fs::write(file, text)?;
    Ok(())
}

fn finish(mut save: Command) -> Result<(), Box<dyn Error>> {
    if save.status()?.success() {
        Ok(())
    } else {
        Err("the pictures were not read or saved".into())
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
