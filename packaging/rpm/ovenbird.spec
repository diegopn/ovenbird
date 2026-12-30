%{!?ovenbird_repository:%global ovenbird_repository 0}
Name: ovenbird
Version: %{ovenbird_version}
Release: 1%{?dist}
Summary: LaTeX editor and bibliography manager for GNOME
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
Ovenbird is a native GNOME LaTeX editor with source and visual editing, PDF
previews and a local BibTeX bibliography manager. Open a project folder to
organize files, compile documents and insert citations from your library.

Features

- Edit .tex files in source and visual modes with shared undo and redo.
- Organize project files and insert tables, equations, images and citations.
- Search, tag, import and export local BibTeX references.
- Compile documents with supported LaTeX engines and preview the resulting
  PDF.
- Start from bundled ABNT, IEEE, ACM, Elsevier and Springer Nature templates.

Projects remain ordinary files on your computer. Visual editing supports a
subset of LaTeX and preserves unsupported commands as source text. Compilation
requires a supported LaTeX engine available to the application.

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
