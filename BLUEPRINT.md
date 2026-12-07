# Technical Blueprint

## Purpose and scope
Ovenbird is a native desktop workspace for editing LaTeX projects, compiling documents, previewing output, and managing a local BibTeX library. Project documents remain ordinary files chosen by the user.

## Application structure
- src/main.rs and src/app/ initialize the application and coordinate the main window and actions.
- src/ui/editor.rs exposes the editor interface; src/ui/editor/ contains editing, search, visual mode, diagnostics, and history responsibilities.
- src/project.rs and src/history.rs manage project files and edit history.
- src/references/ handles BibTeX parsing, import/export, lookup, and local library workflows.
- src/latex/ contains parsing, compilation, diagnostics, and templates.
- data/ stores metadata, icons, and styles; po/ stores translations.
- meson.build integrates native dependencies and the Rust application; flatpak/ contains packaging configuration.

## Data and process boundaries
The visual editor supports a documented subset of LaTeX and preserves source text it cannot represent. Compilation intermediates belong in the private application cache, not user project folders. The reference library stays local and exportable as BibTeX.

## Validation and maintenance
Keep translations aligned, preserve template notices, and use the Meson integration build for project checks. Do not broaden file access or Flatpak permissions beyond the application workflow.
