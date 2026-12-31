use super::*;
use crate::latex::templates::{create_project, TEMPLATES};
use crate::project::{decode_text, encode_text};
use crate::storage::atomic_write;

fn refresh_gtk() {
    let context = gtk::glib::MainContext::default();
    for _ in 0..32 {
        if !context.pending() {
            break;
        }
        context.iteration(false);
    }
}

fn replace_visible(editor: &LatexEditor, old: &str, new: &str) {
    let buffer = &editor.visual_buffer;
    let text = buffer_text(buffer);
    let start = text[..text.find(old).expect("visible text")]
        .chars()
        .count();
    let end = start + old.chars().count();
    buffer.select_range(
        &buffer.iter_at_offset(end as i32),
        &buffer.iter_at_offset(start as i32),
    );
    assert_eq!(editor.selected_text(), old);
    let (mut start_iter, mut end_iter) = buffer.selection_bounds().unwrap();
    buffer.delete(&mut start_iter, &mut end_iter);
    refresh_gtk();
    let mut cursor = buffer.iter_at_offset(start as i32);
    buffer.insert(&mut cursor, new);
    refresh_gtk();
}

pub(super) fn ieee_document_round_trip() {
    let root = std::env::temp_dir().join(format!(
        "ovenbird-academic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let template = *TEMPLATES
        .iter()
        .find(|template| template.id == "ieeetran")
        .unwrap();
    let (_, path) = create_project(
        template,
        &root,
        "paper",
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/templates"),
    )
    .unwrap();
    let original = std::fs::read_to_string(&path).unwrap();
    let source = original
        .replace(
            r"\begin{document}",
            "\\newcommand{\\custom}[1]{#1}\n\\begin{document}",
        )
        .replace(
            "Start writing here. Here is an example citation:",
            r"Start writing here. Formula $x^2 + y_{12}$. \custom{Source retained}. Citation:",
        )
        .replace(
            r"\bibliographystyle{IEEEtran}",
            "\\begin{itemize}\n\\item First item.\n\\item Second item.\n\\end{itemize}\n\n\\bibliographystyle{IEEEtran}",
        );
    assert_ne!(source, original);
    atomic_write(&path, source.as_bytes()).unwrap();

    let editor = LatexEditor::new();
    editor.set_file(Some(path.clone()));
    editor.load_text(&source);
    editor.set_citation_labels(HashMap::from([(
        "lamport1994".to_owned(),
        "Lamport, 1994".to_owned(),
    )]));
    editor.set_mode(EditorMode::Visual);
    let projection = buffer_text(&editor.visual_buffer);
    for text in [
        "Article title",
        "Introduction",
        "x²+y₁₂",
        "(Lamport, 1994)",
        "• First item.",
        r"\custom{Source retained}",
        &crate::i18n::gettext("Abstract"),
        &crate::i18n::gettext("Keywords"),
    ] {
        assert!(projection.contains(text), "{text}");
    }
    editor.set_mode(EditorMode::Code);
    editor.set_mode(EditorMode::Visual);
    assert_eq!(editor.text(), source);
    assert!(!editor.dirty());

    replace_visible(&editor, "Start writing here.", "Café & 50% x_y");
    let edited = source.replace("Start writing here.", r"Café \& 50\% x\_y");
    assert_eq!(editor.text(), edited);
    assert!(editor.dirty());
    editor.undo();
    assert_eq!(editor.text(), source);
    assert!(!editor.dirty());
    editor.redo();
    assert_eq!(editor.text(), edited);

    let bytes = encode_text(&editor.text(), Default::default()).unwrap();
    atomic_write(&path, &bytes).unwrap();
    editor.mark_saved(&edited);
    assert!(!editor.dirty());
    assert_eq!(std::fs::read(&path).unwrap(), edited.as_bytes());

    let (reopened, encoding) = decode_text(&std::fs::read(&path).unwrap());
    assert_eq!(encode_text(&reopened, encoding).unwrap(), bytes);
    let editor = LatexEditor::new();
    editor.set_file(Some(path));
    editor.load_text(&reopened);
    editor.set_mode(EditorMode::Visual);
    replace_visible(&editor, "Café", "Café 🌍");
    assert_eq!(editor.text(), edited.replace("Café", "Café 🌍"));
    editor.undo();
    assert_eq!(editor.text(), edited);
    assert!(!editor.dirty());
    let projection = editor.runtime.borrow().visual_document.clone().unwrap();
    let citation = projection
        .spans()
        .iter()
        .find(|span| span.styles.contains(&VisualStyle::Citation))
        .unwrap();
    let buffer = &editor.visual_buffer;
    let mut start = buffer.iter_at_offset((citation.visible.start + 1) as i32);
    let mut end = buffer.iter_at_offset((citation.visible.end - 1) as i32);
    buffer.delete(&mut start, &mut end);
    refresh_gtk();
    assert_eq!(editor.text(), edited.replace(r"\cite{lamport1994}", ""));
    editor.undo();
    assert_eq!(editor.text(), edited);
    assert!(!editor.dirty());
    editor.redo();
    assert_eq!(editor.text(), edited.replace(r"\cite{lamport1994}", ""));
    editor.undo();

    let projection = editor.runtime.borrow().visual_document.clone().unwrap();
    let formula = projection
        .spans()
        .iter()
        .find(|span| span.styles.contains(&VisualStyle::Math))
        .unwrap();
    let edit = prepare_projected_edit(
        &editor.runtime.borrow(),
        &editor.text(),
        formula.visible.clone(),
        "$z_1$",
        true,
    )
    .unwrap();
    editor.apply_visual_action(edit, None, "element:edit");
    assert_eq!(editor.text(), edited.replace("$x^2 + y_{12}$", "$z_1$"));
    editor.undo();
    assert_eq!(editor.text(), edited);

    replace_visible(&editor, "First item.", "Edited item.");
    assert_eq!(editor.text(), edited.replace("First item.", "Edited item."));
    editor.undo();
    assert_eq!(editor.text(), edited);
    editor.redo();
    assert_eq!(editor.text(), edited.replace("First item.", "Edited item."));
    std::fs::remove_dir_all(root).unwrap();
}
