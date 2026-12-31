use gtk::prelude::*;
use ovenbird_core::editor::LatexEditor;
use ovenbird_core::history::EditorMode;
use std::fmt::Write;
use std::time::Instant;

fn memory_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| {
        line.strip_prefix("VmRSS:")?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    })
}

fn cpu_ticks() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let fields = stat
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    Some(fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?)
}

fn measure(label: &str, ticks_per_second: Option<u64>, operation: impl FnOnce()) {
    let cpu_start = cpu_ticks();
    let start = Instant::now();
    operation();
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let cpu_ms = cpu_start
        .zip(cpu_ticks())
        .zip(ticks_per_second)
        .filter(|(_, frequency)| *frequency != 0)
        .map(|((start, end), frequency)| (end - start) as f64 * 1000.0 / frequency as f64);
    println!(
        "{label}: {elapsed:.2} ms, CPU {cpu_ms:?} ms, RSS {:?} KiB",
        memory_kib()
    );
}

fn main() {
    let paragraphs = std::env::args()
        .nth(1)
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(5000);
    let mut source = String::from("\\documentclass{article}\n\\begin{document}\n");
    for index in 0..paragraphs {
        writeln!(source, "\\section{{Section {index}}}").unwrap();
        writeln!(
            source,
            "A paragraph with \\textbf{{formatted text}} and a reference \\cite{{example}}.\n"
        )
        .unwrap();
    }
    source.push_str("\\end{document}\n");
    println!("Document: {} bytes, {paragraphs} sections", source.len());

    gtk::init().expect("A graphical session is required");
    let start = Instant::now();
    let editor = LatexEditor::new();
    println!(
        "construction: {:.2} ms, RSS {:?} KiB",
        start.elapsed().as_secs_f64() * 1000.0,
        memory_kib()
    );
    let ticks_per_second = std::process::Command::new("getconf")
        .arg("CLK_TCK")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .and_then(|value| value.trim().parse().ok());
    measure("load_code", ticks_per_second, || editor.load_text(&source));
    measure("type_50_characters", ticks_per_second, || {
        for _ in 0..50 {
            let mut end = editor.source_buffer.end_iter();
            editor.source_buffer.insert(&mut end, "x");
        }
    });
    measure("undo", ticks_per_second, || editor.undo());
    measure("enter_visual", ticks_per_second, || {
        editor.set_mode(EditorMode::Visual)
    });
    measure("return_to_code", ticks_per_second, || {
        editor.set_mode(EditorMode::Code)
    });
}
