use ovenbird_core::bibtex::{entry_matches_search, parse_bibtex};
use ovenbird_core::references::library::LocalLibrary;
use std::fmt::Write;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn measure<T>(label: &str, operation: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let result = operation();
    println!(
        "{label}: {:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
    result
}

fn bibliography(range: std::ops::Range<usize>) -> String {
    let mut source = String::new();
    for index in range {
        writeln!(source, "@article{{paper{index},").unwrap();
        writeln!(source, "  author = {{Family {}, Given}},", index % 400).unwrap();
        writeln!(source, "  title = {{Research paper {index}}},").unwrap();
        writeln!(
            source,
            "  year = {{2024}}, keywords = {{research, testing}}"
        )
        .unwrap();
        writeln!(source, "}}\n").unwrap();
    }
    source
}

fn main() {
    let first = bibliography(0..2000);
    let second = bibliography(1000..3000);
    let first = measure("parse_2000", || parse_bibtex(&first).unwrap());
    let second = measure("parse_overlapping_2000", || parse_bibtex(&second).unwrap());
    let mut library = LocalLibrary::empty();
    assert_eq!(measure("import_2000", || library.merge_import(first)), 2000);
    assert_eq!(
        measure("import_overlap", || library.merge_import(second)),
        1000
    );
    let matches = measure("search_3000", || {
        library
            .bibliography
            .entries
            .iter()
            .filter(|entry| entry_matches_search(entry, "paper 42"))
            .count()
    });
    assert!(matches > 0);

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "ovenbird-library-benchmark-{}-{timestamp}",
        std::process::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    library.path = directory.join("library.bib");
    library.directory = directory.clone();
    let saved = measure("save_3000", || library.save());
    std::fs::remove_dir_all(directory).unwrap();
    saved.unwrap();
}
