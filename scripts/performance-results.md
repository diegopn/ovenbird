# Performance comparison

The comparison used the previous revision with the existing local changes and
the optimized working tree. Both were built in the debug profile with Rust
1.100.1 on an Intel Core i7-1185G7 and Intel Iris Xe graphics. The repository
pins Rust 1.92, which was unavailable in the test environment. Results may
differ with the pinned compiler, a release build or another graphics driver.
The individual measurements are in [performance-samples.json](performance-samples.json).

## Application

The values below are medians of five alternating runs. Startup ends when the
window responds over D-Bus. Shutdown includes the D-Bus Quit request. The idle
sample starts after a two-second settling period and lasts two seconds.

| Measurement | Before | After |
| --- | ---: | ---: |
| Startup | 208.6 ms | 205.5 ms |
| Shutdown | 16.4 ms | 15.5 ms |
| Idle RSS | 149.4 MiB | 148.9 MiB |
| Idle CPU | 0.0% | 0.0% |
| DRM resident memory | 74.9 MiB | 74.9 MiB |

Startup varied substantially between runs. An earlier batch had startup
medians of 272.3 ms and 249.0 ms. The measurements do not establish a consistent
startup or shutdown improvement. CPU values below the process tick resolution
can appear as zero.

## Editor and references

These are medians of three runs. The editor document has 1,000 sections and
95,946 bytes. The reference workload imports two batches of 2,000 entries with
1,000 overlapping keys, then searches and saves 3,000 entries.

| Measurement | Before | After |
| --- | ---: | ---: |
| Load in Code mode | 23.20 ms | 1.99 ms |
| Type 50 characters | 8.17 ms | 6.88 ms |
| Undo | 24.97 ms | 1.93 ms |
| Enter Visual mode | 23.30 ms | 22.79 ms |
| Return to Code mode | 0.17 ms | 1.53 ms |
| Import 2,000 references | 1,490 ms | 20.42 ms |
| Import overlapping batch | 3,049 ms | 30.93 ms |
| Search 3,000 references | 20.49 ms | 15.83 ms |
| Save 3,000 references | 1,918 ms | 43.33 ms |

Returning to Code mode now releases the visual buffer, which adds work to that
transition. The next entry into Visual mode rebuilds the projection.

## PDF and LaTeX

The PDF test scrolls through a generated 100-page document in 120 timed steps.
The table shows medians of three runs. RSS and DRM values are sampled peaks.
GPU render time is the largest cumulative engine counter observed during a run.

| Measurement | Before | After |
| --- | ---: | ---: |
| PDF peak RSS | 131.1 MiB | 96.7 MiB |
| PDF CPU time | 466 ms | 598 ms |
| PDF DRM resident memory | 56.8 MiB | 57.7 MiB |
| PDF render engine time | 82.0 ms | 86.3 ms |
| First LaTeX build | 300.9 ms | 241.5 ms |
| Repeated LaTeX build | 100.7 ms | 80.9 ms |

The viewport-sized PDF drawing area reduced RAM in this workload while CPU
time and reported render activity increased. A separate 1,000-page scrolling
run completed successfully. LaTeX used the local `latexmk` with a generated
document and an isolated cache. The shorter process polling interval reduced
the time spent waiting for completion.

The GPU counters are driver-specific and may include shared allocations. The
timed scroll workload does not measure frame rate. Use the commands in
`README.md` to repeat the measurements on another system.
