#!/bin/sh
set -eu

template_root=/app/share/io.github.diegopn.ovenbird/templates/vendor
cache_root=/app/share/ovenbird/tectonic-cache
work_root=$(mktemp -d)
trap 'rm -rf "$work_root"' EXIT HUP INT TERM

mkdir -p "$cache_root" "$work_root/xdg-cache/fontconfig"
install -d /app/share/licenses/io.github.diegopn.ovenbird/latex-resources
cp -a licenses/. /app/share/licenses/io.github.diegopn.ovenbird/latex-resources/
cp -a bundles "$cache_root/"
export TECTONIC_CACHE_DIR="$cache_root"
export XDG_CACHE_HOME="$work_root/xdg-cache"

for archive in "$template_root"/*.zip; do
  name=$(basename "$archive" .zip)
  project_root="$work_root/projects/$name"
  mkdir -p "$project_root" "$work_root/output/$name"
  unzip -q "$archive" -d "$project_root"
  source_file=$(find "$project_root" -type f -name main.tex -print -quit)
  if [ -z "$source_file" ]; then
    printf 'No main.tex was found in %s\n' "$archive" >&2
    exit 1
  fi
  source_root=$(dirname "$source_file")
  (cd "$source_root" && /app/bin/tectonic --only-cached --outdir "$work_root/output/$name" "$(basename "$source_file")")
done

mkdir -p "$work_root/projects/common" "$work_root/output/common"
cat > "$work_root/projects/common/main.tex" <<'TEX'
\documentclass{article}
\usepackage[margin=1in]{geometry}
\usepackage{amsmath,amssymb,mathtools}
\usepackage{graphicx,xcolor,booktabs,hyperref,listings,csquotes,siunitx}
\usepackage[backend=bibtex,style=authoryear]{biblatex}
\addbibresource{references.bib}
\begin{document}
\section{Offline coverage}
A citation \parencite{sample} and a measured value \SI{12.5}{\meter}.
\begin{align} a^2+b^2 &= c^2 \end{align}
\begin{tabular}{lr} \toprule Item & Value \\ \midrule A & 1 \\ \bottomrule \end{tabular}
\begin{lstlisting}[language=C]
int main(void) { return 0; }
\end{lstlisting}
\printbibliography
\end{document}
TEX
cat > "$work_root/projects/common/references.bib" <<'BIB'
@article{sample,
  author = {Ada Lovelace},
  title = {An Example},
  journaltitle = {Sample Journal},
  year = {1843}
}
BIB
(cd "$work_root/projects/common" && /app/bin/tectonic --only-cached --outdir "$work_root/output/common" main.tex)

find "$cache_root" -type f -name '*.lock' -delete
{
  /app/bin/tectonic --version
  sha256sum "$0" "$template_root"/*.zip
  find "$cache_root" -type f -print0 | sort -z | xargs -0 sha256sum
} | sha256sum | cut -d ' ' -f 1 > "$cache_root/SEED_VERSION"
