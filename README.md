<p align="center">
  <a href="https://diegopn.github.io/ovenbird-site/">
    <img src="data/io.github.diegopn.ovenbird.svg" alt="Ovenbird icon" width="112" />
  </a>
</p>

<h1 align="center">Ovenbird</h1>

<p align="center">A desktop LaTeX editor and local BibTeX reference manager for papers, theses and technical documents.</p>

<p align="center">
  <a href="https://github.com/diegopn/ovenbird/releases/latest">Download</a> ·
  <a href="https://diegopn.github.io/ovenbird-site/">Website</a> ·
  <a href="https://diegopn.github.io/ovenbird-site/manual/">User manual</a>
</p>

<p align="center">
  <a href="https://snapcraft.io/ovenbird">Snap Store</a> ·
  <a href="https://flatpark.org/apps/io.github.diegopn.ovenbird/">FlatPark</a> ·
  <a href="https://apps.microsoft.com/detail/9N4DR8S8J2X8">Microsoft Store</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://www.gtk.org/"><img alt="GTK 4" src="https://img.shields.io/badge/GTK-4A86CF?style=for-the-badge&logo=gnome&logoColor=white"></a>
  <a href="https://gnome.pages.gitlab.gnome.org/libadwaita/"><img alt="Libadwaita" src="https://img.shields.io/badge/Libadwaita-3584E4?style=for-the-badge&logo=gnome&logoColor=white"></a>
  <a href="https://gnome.pages.gitlab.gnome.org/gtksourceview/gtksourceview5/5.0/gtkdoc/"><img alt="GtkSourceView" src="https://img.shields.io/badge/GtkSourceView-5B5B5B?style=for-the-badge"></a>
  <a href="https://mesonbuild.com/"><img alt="Meson" src="https://img.shields.io/badge/Meson-0078D4?style=for-the-badge"></a>
</p>

Ovenbird keeps LaTeX projects as ordinary files while bringing editing, compilation, PDF preview, and reference management into one desktop workspace.

## Highlights

| Workflow | What Ovenbird provides |
| --- | --- |
| Write | Code and visual editing for `.tex`, with shared undo and redo. |
| Organize | Project files and folders, plus tables, equations, images, links, notes, and citations. |
| Cite | A local BibTeX library with search, tags, import, and export. |
| Compile | `latexmk`, `pdflatex`, or Tectonic, with PDF and image previews. |
| Start a document | Bundled ABNT, IEEE, ACM, Elsevier, and Springer Nature templates. |

Visual mode supports a focused subset of LaTeX. Unknown commands and environments remain source text, so unsupported content is preserved.
The interface is available in English, Brazilian Portuguese, Spanish, French, and Italian.

## Screenshots

<table>
  <tr>
    <td align="center"><strong>LaTeX editor and PDF preview</strong></td>
    <td align="center"><strong>Local reference library</strong></td>
  </tr>
  <tr>
    <td><img src="data/screenshots/store/editor.png" alt="Ovenbird LaTeX editor with a compiled PDF preview" width="100%"></td>
    <td><img src="data/screenshots/store/references.png" alt="Ovenbird local library showing searchable BibTeX references" width="100%"></td>
  </tr>
</table>

## Building from source on Linux

A native build requires GTK 4 4.20 or newer, libadwaita 1.8 or newer, GtkSourceView 5.18 or newer, and libpanel 1.10.4 or newer. Package versions vary by distribution release; for example, Debian 13 (Trixie) does not meet these minimums. Meson reports when an installed library is too old.

### Fedora and compatible RPM distributions

On Fedora, use DNF:

```sh
sudo dnf install gcc rustup pkgconf-pkg-config meson ninja-build gettext-devel gtk4-devel libadwaita-devel gtksourceview5-devel libpanel-devel desktop-file-utils unzip
```

If your compatible RPM-based distribution uses YUM, use:

```sh
sudo yum install gcc rustup pkgconf-pkg-config meson ninja-build gettext-devel gtk4-devel libadwaita-devel gtksourceview5-devel libpanel-devel desktop-file-utils unzip
```

On Fedora, run `rustup-init` once after installing `rustup`.

### Debian, Ubuntu, and derivatives

```sh
sudo apt-get install build-essential rustup pkg-config meson ninja-build gettext libgtk-4-dev libadwaita-1-dev libgtksourceview-5-dev libpanel-dev desktop-file-utils unzip
```

Use `apt` instead of `apt-get` if you prefer. Choose a release whose packages meet the version minimums above; Debian 13 stable is currently too old for a native build.

### Arch-based distributions

```sh
sudo pacman -S --needed base-devel rustup pkgconf meson ninja gettext gtk4 libadwaita gtksourceview5 libpanel desktop-file-utils unzip
```

### openSUSE Tumbleweed

```sh
sudo zypper install gcc rustup pkgconf-pkg-config meson ninja gettext-tools gtk4-devel libadwaita-devel gtksourceview5-devel libpanel-devel desktop-file-utils unzip
```

For openSUSE Leap, check that the packages in your release meet the version minimums above before building.

### Optional PDF preview

Poppler-GLib enables the embedded PDF preview. Install its development package with your distribution's package manager:

- Fedora/RPM: `sudo dnf install poppler-glib-devel` (or `sudo yum install poppler-glib-devel`)
- Debian/Ubuntu: `sudo apt-get install libpoppler-glib-dev`
- Arch: `sudo pacman -S --needed poppler-glib`
- openSUSE: `sudo zypper install libpoppler-glib-devel`

### Optional LaTeX tools

LaTeX engines are installed separately for native builds. `biblatex` projects may also need Biber:

- Fedora/RPM: `sudo dnf install latexmk texlive biber` (or `sudo yum install latexmk texlive biber`)
- Debian/Ubuntu: `sudo apt-get install latexmk texlive-latex-base biber`
- Arch: `sudo pacman -S --needed texlive-basic texlive-binextra texlive-latex texlive-bibtexextra biber`
- openSUSE Tumbleweed: `sudo zypper install texlive-scheme-basic texlive-latexmk-bin texlive-biber-bin`

### Build and test

These commands are the same on each distribution:

```sh
meson setup build
meson compile -C build
meson test -C build --print-errorlogs
```

The repository pins Rust 1.92.0, including `rustfmt` and Clippy, in `rust-toolchain.toml`; `rustup` selects that toolchain for the project. Do not install the distribution's `rust` package alongside `rustup`. The initial Rust toolchain download requires network access.

Meson invokes Cargo with `Cargo.lock` and network access disabled. Build artifacts and the Cargo home stay inside the build directory. If you already have a build directory from another Meson version, configure a new directory instead of deleting existing project files. See [CONTRIBUTING.md](CONTRIBUTING.md) for the checks to run before submitting Rust changes; GitHub Actions runs them on pushes and pull requests.

### Linux release packages

GitHub Releases provide RPM, DEB and Snap packages for x86_64 and aarch64.
The RPM targets Fedora 44 and the DEB targets Ubuntu 26.04. Other distributions
must meet the runtime library requirements described above. Download the package
for your architecture from [Releases](https://github.com/diegopn/ovenbird/releases/latest).

Install a downloaded package with the corresponding command, substituting its filename.

```sh
sudo dnf install ./ovenbird.rpm
sudo apt install ./ovenbird.deb
sudo snap install --dangerous ./ovenbird.snap
```

Snap packages use strict confinement. File access is available through desktop
portals and the home interface. Removable media access may require
`sudo snap connect ovenbird:removable-media`. Snap Store publishing requires the
`SNAPCRAFT_STORE_CREDENTIALS` repository secret. Native packages
use separately installed LaTeX tools. Strict Snap confinement limits access to
host LaTeX tools.

DEB, RPM and Snap builds produce x86_64/amd64 and aarch64/arm64 packages on
`develop` and `main`. Windows builds produce x86_64 and ARM64 installers and
portable archives.

Every push to `main` runs the release workflow. After the checks and builds pass,
it publishes GitHub Releases, signed APT and RPM repositories, Snaps to stable,
a FlatPark notification and a Microsoft Store submission. Publishing stops if
the required credentials or variables are missing. The DEB and RPM
packages add the Ovenbird repository on installation. Older downloads without
that configuration need a one-time reinstall.

See [release automation](packaging/release/README.md) for the initial setup,
versioning and recovery steps. Store review and system update preferences
control when users receive updates.

## Data and documents

Ovenbird keeps user projects in the folders they choose. Its bibliography, author metadata, and application settings live separately:

| Data | Location |
| --- | --- |
| BibTeX library | `$XDG_DATA_HOME/ovenbird/library.bib` |
| Author catalog | `$XDG_DATA_HOME/ovenbird/authors.json` |
| Author profiles | `$XDG_DATA_HOME/ovenbird/author_profiles.json` |
| App settings | `$XDG_CONFIG_HOME/ovenbird/settings.json` |
| Build PDFs and intermediate files | Ovenbird's private cache, outside the project folder |

The bibliography remains available as standard BibTeX. Tags and author metadata use JSON sidecar files. Imported `.bib` files are added to the local library; during compilation, Ovenbird combines that library with bibliography entries declared by the project in a temporary BibTeX file. Export the library to create a permanent `.bib` file to share.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development and pull request guidance. Bundled template licenses and notices are listed in [src/templates/README.md](src/templates/README.md).

## Support

Sponsorship helps with Ovenbird development, maintenance, documentation, and releases.

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## License

Ovenbird is licensed under the GNU General Public License, version 3 or later. See [LICENSE](LICENSE) for the complete terms. Bundled LaTeX templates retain their own licenses and notices; see [src/templates/README.md](src/templates/README.md).
