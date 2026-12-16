mod features;

use clap::{Parser, Subcommand};
use ductus_core::doc::{Document, Severity};
use ductus_core::eval::Importer;
use ductus_ufo::{UfoOptions, document_to_ufo};
use norad::{Contour, ContourPoint, Font, Glyph, PointType};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "kali", about = "Build Kali Malayalam font from Ductus sources")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build master UFOs from Ductus sources and config.yaml
    Build {
        #[arg(short, long, default_value = "config.yaml")]
        config: PathBuf,
        #[arg(short, long, default_value = "sources/ufo")]
        output: PathBuf,
    },
}

#[derive(Debug, Deserialize)]
struct FontConfig {
    name: String,
    version: String,
    source: PathBuf,
    masters: Vec<MasterConfig>,
}

#[derive(Debug, Deserialize)]
struct MasterConfig {
    style: String,
    weight: u32,
    #[serde(default)]
    params: HashMap<String, f64>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Build { config, output } => build_masters(&config, &output),
    }
}

fn build_masters(config_path: &Path, output_dir: &Path) -> Result<(), String> {
    let config_str = std::fs::read_to_string(config_path)
        .map_err(|e| format!("failed to read {}: {e}", config_path.display()))?;
    let config: FontConfig = serde_yaml::from_str(&config_str)
        .map_err(|e| format!("failed to parse {}: {e}", config_path.display()))?;

    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("failed to create {}: {e}", output_dir.display()))?;

    for (index, master) in config.masters.iter().enumerate() {
        // Problems and notes are the same for every master: print them once.
        let first = index == 0;
        let doc = evaluate_ductus(&config.source, &master.params)?;
        if first {
            print_problems(&config.source, &doc);
        }
        let options = UfoOptions {
            family_name: Some(config.name.clone()),
            style_name: Some(master.style.clone()),
        };
        let mut font = document_to_ufo(&doc, &options).map_err(|e| e.to_string())?;

        add_fallback_glyphs(&mut font, doc.metrics.upm());
        set_font_info(&mut font, &config, master)?;
        set_glyph_order(&mut font);

        let features = features::generate(&doc, &font);
        if first {
            for note in &features.notes {
                eprintln!("note: {note}");
            }
        }
        font.features = features.fea;
        font.lib.insert(
            "public.openTypeCategories".to_string(),
            plist::Value::Dictionary(
                features
                    .categories
                    .into_iter()
                    .map(|(name, category)| (name, plist::Value::String(category.to_string())))
                    .collect(),
            ),
        );

        let ufo_path = output_dir.join(format!("{}-{}.ufo", config.name, master.style));
        font.save(&ufo_path)
            .map_err(|e| format!("failed to save {}: {e}", ufo_path.display()))?;
        println!("Built {}", ufo_path.display());
    }

    Ok(())
}

fn evaluate_ductus(file: &Path, overrides: &HashMap<String, f64>) -> Result<Document, String> {
    let source =
        std::fs::read_to_string(file).map_err(|e| format!("failed to read {}: {e}", file.display()))?;
    let tree = ductus_core::parse::parse(&source)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let program = ductus_core::lower::lower(&tree, &source)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let importer = FsImporter {
        root: file.parent().unwrap_or(Path::new(".")).to_path_buf(),
    };
    ductus_core::eval::evaluate(&program, overrides, &importer)
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Warnings and hints from Ductus, as `ductus check` prints them.
fn print_problems(file: &Path, doc: &Document) {
    for problem in &doc.problems {
        let severity = match problem.severity {
            Severity::Warning => "warning",
            Severity::Hint => "hint",
        };
        let path = problem
            .file
            .clone()
            .unwrap_or_else(|| file.display().to_string());
        eprintln!(
            "{path}:{}:{}: {severity}: {}",
            problem.span.line, problem.span.column, problem.message
        );
    }
}

fn add_fallback_glyphs(font: &mut Font, upm: f64) {
    let layer = font.default_layer_mut();

    if layer.get_glyph(".notdef").is_none() {
        let mut notdef = Glyph::new(".notdef");
        notdef.width = (upm * 0.5).round();
        let x0 = (upm * 0.08).round();
        let x1 = (upm * 0.42).round();
        let y1 = (upm * 0.7).round();
        notdef.contours.push(Contour::new(
            vec![
                ContourPoint::new(x0, 0.0, PointType::Line, false, None, None),
                ContourPoint::new(x1, 0.0, PointType::Line, false, None, None),
                ContourPoint::new(x1, y1, PointType::Line, false, None, None),
                ContourPoint::new(x0, y1, PointType::Line, false, None, None),
            ],
            None,
        ));
        layer.insert_glyph(notdef);
    }

    let empty_glyphs: &[(&str, Option<u32>, f64)] = &[
        ("space", Some(0x0020), (upm * 0.25).round()),
        ("uni00A0", Some(0x00A0), (upm * 0.25).round()),
        ("zwnj", Some(0x200C), 0.0),
        ("zwj", Some(0x200D), 0.0),
    ];

    for &(name, codepoint, width) in empty_glyphs {
        if layer.get_glyph(name).is_none() {
            let mut g = Glyph::new(name);
            g.width = width;
            if let Some(cp) = codepoint
                && let Some(ch) = char::from_u32(cp)
            {
                g.codepoints.insert(ch);
            }
            layer.insert_glyph(g);
        }
    }
}

fn set_font_info(font: &mut Font, config: &FontConfig, master: &MasterConfig) -> Result<(), String> {
    let info = &mut font.font_info;
    info.open_type_os2_weight_class = Some(master.weight);

    let asc = info.ascender.unwrap_or(750.0).round() as i32;
    let desc = info.descender.unwrap_or(-250.0).round() as i32;
    info.open_type_os2_typo_ascender = Some(asc);
    info.open_type_os2_typo_descender = Some(desc);
    info.open_type_os2_typo_line_gap = Some(0);
    info.open_type_hhea_ascender = Some(asc);
    info.open_type_hhea_descender = Some(desc);
    info.open_type_hhea_line_gap = Some(0);

    let mut parts = config.version.split('.');
    let major: i32 = parts
        .next()
        .unwrap_or("0")
        .parse()
        .map_err(|_| format!("invalid version '{}'", config.version))?;
    let minor: u32 = parts
        .next()
        .unwrap_or("0")
        .parse()
        .map_err(|_| format!("invalid version '{}'", config.version))?;
    info.version_major = Some(major);
    info.version_minor = Some(minor);

    Ok(())
}

fn set_glyph_order(font: &mut Font) {
    let mut names: Vec<String> = font
        .default_layer()
        .iter()
        .map(|g| g.name().to_string())
        .collect();
    names.sort();
    if let Some(pos) = names.iter().position(|n| n == ".notdef") {
        let notdef = names.remove(pos);
        names.insert(0, notdef);
    }
    font.lib.insert(
        "public.glyphOrder".to_string(),
        plist::Value::Array(names.into_iter().map(plist::Value::String).collect()),
    );
}

struct FsImporter {
    root: PathBuf,
}

impl Importer for FsImporter {
    fn load(&self, path: &str, from: Option<&str>) -> Result<(String, String), String> {
        let base = match from {
            Some(from) => PathBuf::from(from)
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default(),
            None => self.root.clone(),
        };
        let joined = base.join(path);
        let canonical = joined
            .canonicalize()
            .map_err(|e| format!("error reading {}: {e}", joined.display()))?;
        let source = std::fs::read_to_string(&canonical)
            .map_err(|e| format!("error reading {}: {e}", canonical.display()))?;
        Ok((canonical.to_string_lossy().into_owned(), source))
    }
}
