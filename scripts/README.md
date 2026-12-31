# Performance measurements

See [Performance comparison](performance-results.md) for the measured results
and their limits.

On Linux, run the benchmark against a built executable from a graphical session.
It opens and closes a separate window with temporary application data.

```sh
python3 scripts/benchmark-performance.py /path/to/ovenbird --runs 3 --idle-seconds 3
```

The script requires `dbus-run-session` and `gdbus`. It uses a private D-Bus session,
a memory-backed settings backend and disables accessibility for the isolated run.
It reports time until the window action group responds, time from requesting Quit
until process exit, resident memory and CPU usage during the idle interval. The
startup measurement does not measure the first painted frame. Runs share the
operating system's file cache, so the first run is not necessarily a cold start.

When the graphics driver exposes DRM counters in `/proc`, the script reports
per-engine activity and the resident memory reported by the process's DRM clients.
Shared graphics memory may be counted more than once. Missing counters appear as
`null`. Compare builds under the same display, driver, power settings and workload.
Use the workload sampler to measure a command's wall time, CPU time, sampled
peak RSS and available DRM counters. It writes its summary to standard error.
The GPU counters are cumulative maxima observed during sampling, not GPU
utilization percentages. Short-lived peaks can be missed. Use
`--include-children` to sample subprocesses as well. Summed RSS and graphics
memory can count shared pages more than once. CPU time includes reaped children.
Wall time includes process launch and sampling overhead.

```sh
python3 scripts/benchmark-workload.py --runs 3 -- /path/to/command arguments
```

To measure editor work on a generated document, run the GTK example from a
present graphical session. The optional argument is the number of sections.

```sh
cargo run --release --locked --example editor_performance -- 5000
```

The example reports wall time, CPU time and Linux RSS after loading, typing,
undoing and switching modes. Run it against both revisions with the same build
profile. Short operations can fall below the CPU timer's resolution.

For a PDF scrolling workload, pass a local PDF to the preview example:

```sh
python3 scripts/generate-benchmark-pdf.py /path/to/new-test.pdf --pages 100
cargo build --release --locked --features poppler-preview --example pdf_performance
python3 scripts/benchmark-workload.py -- target/release/examples/pdf_performance /path/to/new-test.pdf
```

The generator creates a new file and refuses to overwrite an existing one.
The example opens the preview and scrolls through the document in 120 steps.
Run the built example with `benchmark-workload.py` to sample CPU, RAM and DRM
counters during scrolling. Keep the PDF, display and build profile the same
when comparing revisions.

The library example generates overlapping BibTeX imports, searches the merged
entries and saves to a temporary directory that it removes after the run.

```sh
cargo run --release --locked --example library_performance
```

To measure LaTeX compilation, build the example and sample its process tree.
It uses a generated document and a temporary cache, then removes both. It
requires `latexmk` or `pdflatex` on `PATH`.

```sh
cargo build --release --locked --example latex_performance
python3 scripts/benchmark-workload.py --include-children -- target/release/examples/latex_performance
```
