# Tectonic sources and LaTeX resources

The Flatpak manifests build Tectonic 0.17.0 from its pinned upstream commit.
The Cargo source list supplies the locked dependencies before the build starts.

`tectonic-resources.tar.xz` contains the cached bundle data used by the
bundled templates and the common-package compilation in
`../prepare-tectonic-cache.sh`. It was captured from Tectonic's
`default_bundle_v33.tar` at
https://relay.fullyjustified.net/default_bundle_v33.tar using Tectonic 0.17.0.
It contains the bundle index and cached files, without generated format files.
The Flatpak build regenerates formats and verifies the covered documents with
`--only-cached`. Other LaTeX packages may be absent.

Archive SHA-256:
`f46a02db6ee007105cef8434ad652a79091c56d8a3de6283844ca741dc95b11d`

Individual resources retain their upstream licenses. See the
[TeX Live copying conditions](https://tug.org/texlive/copying.html) and
the notices in the respective resource files.

`licenses/` provides reference texts for the license families found in the
resource cache. The Flatpak build installs them under
`/app/share/licenses/io.github.diegopn.ovenbird/latex-resources/`.
Copyright and package-specific notices remain in the cached files. These
reference texts do not replace those notices or establish a single license
for the cache. The texts are from the SPDX License List
(https://github.com/spdx/license-list-data/tree/main/text).

## Release manifest

The stable manifest is `flatpak/io.github.diegopn.ovenbird.release.json`.
It builds Ovenbird from the local source tree and includes the pinned
Tectonic resources. FlatPark maintains its own package using the official
Linux DEB releases. See `packaging/metadata/README.md` for catalog metadata
updates.
