Name: ovenbird
Version: %{ovenbird_version}
Release: 1%{?dist}
Summary: Native GNOME LaTeX workspace
License: GPL-3.0-or-later
URL: https://github.com/diegopn/ovenbird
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
Ovenbird is a GNOME workspace for editing LaTeX projects and managing BibTeX references.

%prep
%autosetup

%build
%meson --buildtype=release
%meson_build

%install
%meson_install
%find_lang ovenbird

%files -f ovenbird.lang
%{_bindir}/ovenbird
%{_datadir}/applications/io.github.diegopn.ovenbird.desktop
%{_datadir}/metainfo/io.github.diegopn.ovenbird.metainfo.xml
%{_datadir}/icons/hicolor/*/apps/io.github.diegopn.ovenbird*
%{_datadir}/icons/hicolor/scalable/actions/*
%{_datadir}/io.github.diegopn.ovenbird/
%license %{_datadir}/licenses/io.github.diegopn.ovenbird/
