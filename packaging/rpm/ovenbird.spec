%{!?ovenbird_repository:%global ovenbird_repository 0}
Name: ovenbird
Version: %{ovenbird_version}
Release: 1%{?dist}
Summary: LaTeX editor and BibTeX reference manager
License: GPL-3.0-or-later
URL: https://diegopn.github.io/ovenbird-site/
Source0: ovenbird-%{version}.tar.gz
BuildRequires: gcc
BuildRequires: meson
BuildRequires: ninja-build
BuildRequires: pkgconf-pkg-config
BuildRequires: gtk4-devel >= 4.20
BuildRequires: libadwaita-devel >= 1.8
BuildRequires: gtksourceview5-devel >= 5.18
BuildRequires: libpanel-devel >= 1.10.4
BuildRequires: poppler-glib-devel
BuildRequires: gettext
BuildRequires: desktop-file-utils
Requires: gtk4 >= 4.20
Requires: libadwaita >= 1.8
Requires: gtksourceview5 >= 5.18
Requires: libpanel >= 1.10.4
Requires: unzip

%description
Ovenbird is a desktop LaTeX editor and local BibTeX reference manager for
papers, theses and technical documents. Open a project folder to edit .tex
files, organize supporting files and preview compiled PDFs.

Features

- Edit LaTeX source or use visual mode, with shared undo and redo.
- Insert sections, lists, equations, images, tables and citations from the
  editor.
- Search and filter the local bibliography by author, year, tag or reference
  type. Import and export .bib files.
- View reference details and copy formatted citations.
- Compile documents with a supported LaTeX engine and view the PDF beside the
  editor.
- Start from bundled ABNT, IEEE, ACM, Elsevier and Springer Nature templates.

Projects stay in the folders you choose. The bibliography is stored separately
and can be exported as BibTeX.

Visual mode supports a subset of LaTeX and preserves unsupported commands as
source text.

PDF compilation requires a supported LaTeX engine. Some packages include an
engine, while others use one installed on the system. Available LaTeX packages
depend on the engine and its resources.

The interface is available in English, Brazilian Portuguese, Spanish, French
and Italian.

%prep
%autosetup

%build
%meson --buildtype=release
%meson_build

%install
%meson_install
%find_lang ovenbird
%if %{ovenbird_repository}
install -Dm644 packaging/linux-repository/ovenbird.asc %{buildroot}/etc/pki/rpm-gpg/RPM-GPG-KEY-ovenbird
install -Dm644 packaging/linux-repository/ovenbird.repo %{buildroot}/etc/yum.repos.d/ovenbird.repo
%endif

%files -f ovenbird.lang
%{_bindir}/ovenbird
%{_datadir}/applications/io.github.diegopn.ovenbird.desktop
%{_datadir}/metainfo/io.github.diegopn.ovenbird.metainfo.xml
%{_datadir}/icons/hicolor/*/apps/io.github.diegopn.ovenbird*
%{_datadir}/icons/hicolor/scalable/actions/*
%{_datadir}/io.github.diegopn.ovenbird/
%license %{_datadir}/licenses/io.github.diegopn.ovenbird/
%if %{ovenbird_repository}
%config(noreplace) /etc/yum.repos.d/ovenbird.repo
/etc/pki/rpm-gpg/RPM-GPG-KEY-ovenbird
%endif
