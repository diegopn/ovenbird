use ovenbird_core::build::{compile_latex, find_latex_engine, LatexEngine};
use std::fmt::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn run(directory: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::env::set_var("HOME", directory);
    std::env::set_var("XDG_CACHE_HOME", directory.join("cache"));
    match find_latex_engine() {
        Some((LatexEngine::LatexMk | LatexEngine::PdfLatex, _)) => {}
        _ => return Err("Install latexmk or pdflatex to run this benchmark offline.".into()),
    }
    let mut source = String::from("\\documentclass{article}\n\\begin{document}\n");
    for section in 0..150 {
        writeln!(source, "\\section{{Section {section}}}").unwrap();
        writeln!(
            source,
            "A paragraph with a formula \\(x^2 + y^2 = z^2\\).\n"
        )
        .unwrap();
    }
    source.push_str("\\end{document}\n");
    let path = directory.join("document.tex");
    std::fs::write(&path, source)?;
    for label in ["first_build", "repeated_build"] {
        let started = Instant::now();
        let result = compile_latex(&path).map_err(std::io::Error::other)?;
        assert!(result.pdf_path.is_file());
        println!(
            "{label}: {:.2} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "ovenbird-latex-benchmark-{}-{timestamp}",
        std::process::id()
    ));
    std::fs::create_dir(&directory)?;
    let result = run(&directory);
    std::fs::remove_dir_all(directory)?;
    result
}
