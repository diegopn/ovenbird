use super::*;

#[test]
fn preserves_source_spans_for_nested_formatting() {
    let source = "\\section{Introdução}\nTexto \\textbf{forte}.";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), "Introdução\nTexto forte.");
    assert_eq!(document.source(), source);
    let spans = document.spans();
    let heading = spans
        .iter()
        .find(|span| &source[span.source.clone()] == "Introdução")
        .unwrap();
    assert_eq!(heading.visible, 0..10);
    assert_eq!(heading.styles, [VisualStyle::Heading(1)]);
    let bold = spans
        .iter()
        .find(|span| &source[span.source.clone()] == "forte")
        .unwrap();
    assert_eq!(bold.visible, 17..22);
    assert_eq!(bold.styles, [VisualStyle::Bold]);
    assert!(spans
        .iter()
        .any(|span| span.kind == VisualKind::Syntax && span.visible.is_empty()));
    assert_source_covered(source, &document);
}

#[test]
fn nested_styles_use_character_offsets() {
    let source = "Café \\textbf{forte \\emph{🌍}}.";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), "Café forte 🌍.");
    let nested = document
        .spans()
        .iter()
        .find(|span| &source[span.source.clone()] == "🌍")
        .unwrap();
    assert_eq!(nested.visible, 11..12);
    assert_eq!(nested.styles, [VisualStyle::Bold, VisualStyle::Italic]);
    assert_source_covered(source, &document);
}

#[test]
fn heading_options_and_star_are_preserved() {
    let source = "\\section*[curto]{Título} \\subsection[Abreviado]{Longo}";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), "Título Longo");
    assert!(document
        .spans()
        .iter()
        .any(|span| &source[span.source.clone()] == "Título"
            && span.styles == [VisualStyle::Heading(1)]));
    assert_source_covered(source, &document);
}

#[test]
fn unknown_commands_remain_visible() {
    let source = "Antes \\custom[opt]{x} e \\begin{custom}a \\textbf{b}\n\\end{custom} depois.";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), source);
    for expected in [
        "\\custom[opt]{x}",
        "\\begin{custom}a \\textbf{b}\n\\end{custom}",
    ] {
        assert!(document.spans().iter().any(
            |span| span.kind == VisualKind::Syntax && &source[span.source.clone()] == expected
        ));
    }
    assert_source_covered(source, &document);
}

#[test]
fn incomplete_and_commented_commands_remain_recoverable() {
    let source = "A % \\textbf{not bold}\n\\textbf{incompleto";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), source);
    assert_source_covered(source, &document);
}

#[test]
fn unknown_starred_commands_and_verbatim_stay_literal() {
    let source = r"\custom*[opt]{x} \verb|\textbf{x}|";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), source);
    assert!(document
        .spans()
        .iter()
        .any(|span| span.kind == VisualKind::Syntax
            && &source[span.source.clone()] == r"\custom*[opt]{x}"));
    assert!(document
        .spans()
        .iter()
        .any(|span| span.kind == VisualKind::Syntax
            && &source[span.source.clone()] == r"\verb|\textbf{x}|"));
    assert_source_covered(source, &document);
}

fn assert_source_covered(source: &str, document: &VisualDocument) {
    let mut source_offset = 0;
    let mut visible_offset = 0;
    for span in document.spans() {
        assert_eq!(span.source.start, source_offset);
        assert_eq!(span.visible.start, visible_offset);
        source_offset = span.source.end;
        visible_offset = span.visible.end;
        assert!(source.is_char_boundary(source_offset));
    }
    assert_eq!(source_offset, source.len());
    assert_eq!(visible_offset, document.text().chars().count());
}

#[test]
fn replaces_unicode_text_without_reformatting_source() {
    let document = VisualDocument::parse("Café \\textbf{forte}.");
    assert_eq!(
        document.replace(5..10, "leve").unwrap(),
        "Café \\textbf{leve}."
    );
    let document = VisualDocument::parse("🌍 ação \\emph{é}!");
    assert_eq!(
        document.replace(2..6, "órbita").unwrap(),
        "🌍 órbita \\emph{é}!"
    );
}

#[test]
fn deletes_across_formatting_without_removing_delimiters() {
    let document = VisualDocument::parse("Antes \\textbf{muito \\emph{forte}} depois.");
    assert_eq!(
        document.replace(9..14, "").unwrap(),
        "Antes \\textbf{mui\\emph{rte}} depois."
    );
    let document = VisualDocument::parse("abc \\textbf{def} ghi");
    assert_eq!(document.replace(2..9, "").unwrap(), "ab\\textbf{}hi");
}

#[test]
fn rejects_partial_atomic_edit() {
    let document = VisualDocument {
        source: r"A \cite{key} B".to_owned(),
        text: "A [Author] B".to_owned(),
        spans: vec![
            VisualSpan {
                source: 0..2,
                visible: 0..2,
                kind: VisualKind::Text,
                styles: vec![],
            },
            VisualSpan {
                source: 2..12,
                visible: 2..10,
                kind: VisualKind::Atomic,
                styles: vec![],
            },
            VisualSpan {
                source: 12..14,
                visible: 10..12,
                kind: VisualKind::Text,
                styles: vec![],
            },
        ],
    };
    assert_eq!(
        document.replace(3..5, ""),
        Err(VisualEditError::PartialAtomic)
    );
    assert_eq!(
        document.replace(4..4, "x"),
        Err(VisualEditError::PartialAtomic)
    );
    assert_eq!(document.replace(2..10, "").unwrap(), "A  B");
    assert_eq!(document.replace(1..11, "").unwrap(), "AB");
    assert_eq!(document.replace(2..10, "X&").unwrap(), "A X\\& B");
}

#[test]
fn escapes_inserted_text() {
    let document = VisualDocument::parse("Café.");
    assert_eq!(
        document.replace(4..4, " & 50% x_y").unwrap(),
        "Café \\& 50\\% x\\_y."
    );
    assert_eq!(
        document.replace(0..4, "#$%&_{}~^\\").unwrap(),
        r"\#\$\%\&\_\{\}\textasciitilde{}\textasciicircum{}\textbackslash{}."
    );
}

#[test]
fn insertions_at_style_edges_keep_the_style() {
    let document = VisualDocument::parse(r"A \textbf{B} C");
    assert_eq!(document.replace(2..2, "x").unwrap(), r"A \textbf{xB} C");
    assert_eq!(document.replace(3..3, "x").unwrap(), r"A \textbf{Bx} C");
    let document = VisualDocument::parse(r"A \textbf{} C");
    assert_eq!(document.replace(2..2, "x").unwrap(), r"A \textbf{x} C");
}

#[test]
fn edits_visible_unknown_syntax_literally() {
    let document = VisualDocument::parse(r"A \custom[opt]{x} B");
    assert_eq!(
        document.replace(15..16, "y_1").unwrap(),
        r"A \custom[opt]{y_1} B"
    );
    assert_eq!(
        document.replace(0..4, "x"),
        Err(VisualEditError::MixedSyntax)
    );
}

#[test]
fn rejects_invalid_ranges_without_changing_source() {
    let document = VisualDocument::parse("é🌍");
    let start = 2;
    let end = 1;
    assert_eq!(
        document.replace(start..end, ""),
        Err(VisualEditError::InvalidRange)
    );
    assert_eq!(
        document.replace(0..3, ""),
        Err(VisualEditError::InvalidRange)
    );
    assert_eq!(
        document.replace(3..3, "x"),
        Err(VisualEditError::InvalidRange)
    );
    assert_eq!(document.source(), "é🌍");
    assert_eq!(VisualDocument::parse("").replace(0..0, "é").unwrap(), "é");
}

#[test]
fn inserted_special_characters_round_trip_as_single_elements() {
    let plain = "#$%&_{}~^\\";
    let source = VisualDocument::parse("").replace(0..0, plain).unwrap();
    assert_eq!(
        source,
        r"\#\$\%\&\_\{\}\textasciitilde{}\textasciicircum{}\textbackslash{}"
    );
    let document = VisualDocument::parse(&source);
    assert_eq!(document.text(), plain);
    assert_eq!(document.spans().len(), plain.chars().count());
    assert!(document
        .spans()
        .iter()
        .all(|span| span.kind == VisualKind::Atomic));
    assert_source_covered(&source, &document);
    assert_eq!(
        document.replace(7..8, "").unwrap(),
        r"\#\$\%\&\_\{\}\textasciicircum{}\textbackslash{}"
    );
}

#[test]
fn edits_and_inserts_at_escaped_character_boundaries() {
    let document = VisualDocument::parse(r"é\&🌍");
    assert_eq!(document.text(), "é&🌍");
    assert_eq!(document.replace(1..1, "x").unwrap(), r"éx\&🌍");
    assert_eq!(document.replace(2..2, "x").unwrap(), r"é\&x🌍");
    assert_eq!(document.replace(1..2, "_").unwrap(), r"é\_🌍");
    assert_eq!(document.replace(0..3, "").unwrap(), "");
    let document = VisualDocument::parse(r"\textbf{a\%b}");
    assert_eq!(document.text(), "a%b");
    assert_eq!(document.replace(1..2, "").unwrap(), r"\textbf{ab}");
    assert_eq!(document.replace(1..1, "&").unwrap(), r"\textbf{a\&\%b}");
}

#[test]
fn maps_cursor_positions_and_explicit_commands() {
    let document = VisualDocument::parse(r"é \textbf{🌍x} fim");
    let byte = document.source_offset_at(3).unwrap();
    assert_eq!(&document.source()[..byte], r"é \textbf{🌍");
    assert_eq!(document.visible_offset_at(byte), Some(3));
    assert_eq!(document.visible_offset_at(1), None);
    assert_eq!(document.source_offset_at(100), None);
    assert_eq!(
        document.replace_latex(3..4, r"\cite{key}").unwrap(),
        r"é \textbf{🌍\cite{key}} fim"
    );
    let document = VisualDocument::parse(r"A \custom{x} B");
    assert_eq!(document.replace(0..14, "").unwrap(), "");
}

#[test]
fn projects_academic_blocks_without_duplicate_lines() {
    let source = "\\begin{abstract}\nResumo \\textbf{curto}. % nota\n\\end{abstract}\n\\begin{IEEEkeywords}\nciência, dados\n\\end{IEEEkeywords}";
    let document = VisualDocument::parse(source);
    assert_eq!(
        document.text(),
        "Abstract\nResumo curto. % nota\n\nKeywords\nciência, dados\n"
    );
    let start = document
        .text()
        .chars()
        .collect::<Vec<_>>()
        .windows(5)
        .position(|s| s == ['c', 'u', 'r', 't', 'o'])
        .unwrap();
    assert_eq!(
        document.replace(start..start + 5, "breve").unwrap(),
        source.replace("curto", "breve")
    );
    assert_source_covered(source, &document);
}

#[test]
fn localized_academic_labels_keep_source_offsets() {
    let source = "\\begin{abstract}\nTexto\n\\end{abstract}\n\\begin{IEEEkeywords}\nCiência\n\\end{IEEEkeywords}";
    let document = VisualDocument::parse_with_display_labels(
        "",
        source,
        &|_| None,
        ("Resumo", "Palavras-chave"),
    );
    assert_eq!(
        document.text(),
        "Resumo\nTexto\n\nPalavras-chave\nCiência\n"
    );
    let start = document.text().chars().position(|ch| ch == 'C').unwrap();
    assert_eq!(
        document.replace(start..start + 7, "Pesquisa").unwrap(),
        source.replace("Ciência", "Pesquisa")
    );
    assert_source_covered(source, &document);
}

#[test]
fn projects_simple_lists_and_preserves_other_items() {
    let source = "\\begin{enumerate}\n% nota\n\\item Um\n\\item Dois \\emph{forte}\n\\item\n\\end{enumerate}\n\\begin{itemize}\n\\item Outro\n\\end{itemize}";
    let document = VisualDocument::parse(source);
    assert_eq!(
        document.text(),
        "\n% nota\n1. Um\n2. Dois forte\n3.\n\n• Outro\n"
    );
    let start = document.text().chars().take_while(|&ch| ch != 'D').count();
    assert_eq!(
        document.replace(start..start + 4, "Segundo").unwrap(),
        source.replace("Dois", "Segundo")
    );
    let marker = document.text().chars().take_while(|&ch| ch != '1').count();
    assert_eq!(
        document.replace(marker..marker + 2, "x"),
        Err(VisualEditError::Protected)
    );
    assert_source_covered(source, &document);
}

#[test]
fn complex_lists_and_unknown_nested_environments_stay_source() {
    for source in [
        "\\begin{itemize}\\item[Custom] A\\end{itemize}",
        "\\begin{enumerate}\\item A \\begin{custom}\\item B\\end{custom}\\end{enumerate}",
        "\\begin{itemize}\\item A",
    ] {
        let document = VisualDocument::parse(source);
        assert_eq!(document.text(), source);
        assert_source_covered(source, &document);
    }
    let source = "\\begin{abstract}A \\begin{custom}\\textbf{B}\\end{custom} C\\end{abstract}";
    let document = VisualDocument::parse(source);
    assert_eq!(
        document.text(),
        "Abstract\nA \\begin{custom}\\textbf{B}\\end{custom} C"
    );
    assert_source_covered(source, &document);
}

#[test]
fn shows_only_simple_preamble_titles_as_protected() {
    let body = "\n\\maketitle\nTexto";
    let document =
        VisualDocument::parse_with_preamble("% \\title{Errado}\n\\title{Título simples}\n", body);
    assert_eq!(document.text(), "\nTítulo simples\nTexto");
    let start = 1;
    assert_eq!(
        document.replace(start..start + 6, "x"),
        Err(VisualEditError::Protected)
    );
    let end = start + "Título simples".chars().count();
    assert_eq!(
        document.replace(end..end, "!").unwrap(),
        "\n\\maketitle!\nTexto"
    );
    assert_source_covered(body, &document);
    for preamble in ["", "\\title{Um \\emph{título}}", "% \\title{Comentado}\n"] {
        assert_eq!(
            VisualDocument::parse_with_preamble(preamble, body).text(),
            body
        );
    }
}

#[test]
fn projects_citations_without_changing_keys_or_options() {
    let source =
        r"Antes \cite[ver][p. 4]{silva, ausente} e \textcite{doe}. \nocite{silva} \footcite{doe}";
    let document = VisualDocument::parse_with_labels(source, &|key| match key {
        "silva" => Some("Silva, 2020".to_owned()),
        "doe" => Some("Doe, 2021".to_owned()),
        _ => None,
    });
    assert_eq!(
        document.text(),
        r"Antes (Silva, 2020; ausente) e (Doe, 2021). \nocite{silva} \footcite{doe}"
    );
    let citation = document
        .spans()
        .iter()
        .find(|span| span.styles.contains(&VisualStyle::Citation))
        .unwrap();
    assert_eq!(
        &source[citation.source.clone()],
        r"\cite[ver][p. 4]{silva, ausente}"
    );
    assert_eq!(
        document.replace(citation.visible.start + 1..citation.visible.end, ""),
        Err(VisualEditError::PartialAtomic)
    );
    assert_eq!(
        document
            .replace_latex(citation.visible.clone(), r"\parencite[nota]{doe}")
            .unwrap(),
        source.replace(
            r"\cite[ver][p. 4]{silva, ausente}",
            r"\parencite[nota]{doe}"
        )
    );
    assert_eq!(
        document.replace(citation.visible.clone(), "").unwrap(),
        source.replace(r"\cite[ver][p. 4]{silva, ausente}", "")
    );
    assert_source_covered(source, &document);
}

#[test]
fn projects_safe_math_and_keeps_unknown_math_recoverable() {
    let source = r"A $x^2 + y_{12}$ B \(\alpha \leq x\) C $\frac{a}{b}$ D";
    let document = VisualDocument::parse(source);
    assert_eq!(document.text(), r"A x²+y₁₂ B α≤x C $\frac{a}{b}$ D");
    let formula = document
        .spans()
        .iter()
        .find(|span| span.styles.contains(&VisualStyle::Math))
        .unwrap();
    assert_eq!(
        document
            .replace_latex(formula.visible.clone(), "$z_1$")
            .unwrap(),
        source.replace("$x^2 + y_{12}$", "$z_1$")
    );
    assert_eq!(
        document.replace(formula.visible.clone(), "").unwrap(),
        source.replace("$x^2 + y_{12}$", "")
    );
    assert_source_covered(source, &document);
}

#[test]
fn validates_single_complete_elements_and_keeps_incomplete_source() {
    for source in [
        r"\cite[see]{a,b}",
        r"\autocite{k}",
        "$x^2$",
        r"\(\frac{a}{b}\)",
    ] {
        assert!(VisualDocument::is_editable_element(source), "{source}");
    }
    for source in [
        "",
        r"\nocite{a}",
        r"\cite{}",
        r"\cite{a,}",
        r"\cite{a",
        "$x",
        "$x^{2$",
        r"\cite{a} extra",
        r"\(x\]",
    ] {
        assert!(!VisualDocument::is_editable_element(source), "{source}");
    }
    for source in [r"\cite{a", "$x^{2$", r"\(x\]"] {
        let document = VisualDocument::parse(source);
        assert_eq!(document.text(), source);
        assert_source_covered(source, &document);
    }
}

#[test]
fn citation_labels_can_change_without_changing_source_or_preamble() {
    let source = r"\maketitle A \cite{k} B";
    let preamble = r"\title{Título}";
    let before = VisualDocument::parse_with_preamble_and_labels(preamble, source, &|_| None);
    let after = VisualDocument::parse_with_preamble_and_labels(preamble, source, &|_| {
        Some("Silva, 2020".to_owned())
    });
    assert_eq!(before.text(), "Título A (k) B");
    assert_eq!(after.text(), "Título A (Silva, 2020) B");
    assert_eq!(before.source(), after.source());
    assert_eq!(after.replace(0..1, "x"), Err(VisualEditError::Protected));
    assert_source_covered(source, &after);
}
