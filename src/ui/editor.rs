use crate::commands::{self, LatexInsertion};
use crate::history::{EditorHistory, EditorMode, EditorState};
use crate::latex::{
    self,
    visual_document::{VisualDocument, VisualKind, VisualStyle},
};
use crate::latex_diagnostics::{self, LatexDiagnostic, LatexDiagnosticKind};
use crate::search::find_document_match;
use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;
use gtk::{pango, TextBuffer, TextTag, TextView};
use sourceview5::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const INDENT_PREFIX: &str = r"\hspace{1em}";
const SYNTAX_CHECK_DELAY: Duration = Duration::from_millis(400);
const MAX_VISIBLE_DIAGNOSTICS: usize = 8;
type SyntaxTimer = Rc<RefCell<Option<gtk::glib::SourceId>>>;

struct Runtime {
    file: Option<PathBuf>,
    saved_text: String,
    dirty: bool,
    synchronizing: bool,
    visual_document: Option<VisualDocument>,
    citation_labels: HashMap<String, String>,
    pending_visual_edit: Option<VisualEdit>,
    visual_refresh_pending: bool,
    visual_cursor_after_edit: Option<usize>,
    visual_entry_cursor: Option<(usize, usize)>,
    mode: EditorMode,
    history: EditorHistory,
}

impl Runtime {
    fn project(&self, preamble: &str, body: &str) -> VisualDocument {
        VisualDocument::parse_with_display_labels(
            preamble,
            body,
            &|key| self.citation_labels.get(key).cloned(),
            (
                &crate::i18n::gettext("Abstract"),
                &crate::i18n::gettext("Keywords"),
            ),
        )
    }
}

struct VisualEdit {
    source: String,
    source_cursor: usize,
}

type DirtyCallback = Rc<RefCell<Option<Box<dyn Fn(bool)>>>>;
type HistoryCallback = Rc<RefCell<Option<Box<dyn Fn(bool, bool)>>>>;

pub struct LatexEditor {
    pub root: gtk::Box,
    pub source_buffer: sourceview5::Buffer,
    pub source_view: sourceview5::View,
    pub visual_buffer: TextBuffer,
    pub visual_view: TextView,
    pub stack: gtk::Stack,
    runtime: Rc<RefCell<Runtime>>,
    tags: Rc<HashMap<String, TextTag>>,
    dirty_callback: DirtyCallback,
    history_callback: HistoryCallback,
    diagnostics_revealer: gtk::Revealer,
    diagnostics_heading: gtk::Label,
    diagnostics_list: gtk::Box,
    syntax_error_tag: TextTag,
    diagnostics_timer: SyntaxTimer,
}

#[cfg(test)]
mod academic_tests;
mod construction;
mod diagnostics;
mod document;
mod editing;
mod history;
mod history_helpers;
mod search;
mod utilities;
mod visual;
mod visual_element;

use self::diagnostics::*;
use self::history::*;
use self::history_helpers::*;
use self::utilities::*;
use self::visual::*;
use self::visual_element::*;

#[cfg(test)]
mod tests {
    use super::{
        indent_line_starts, indent_line_text, source_style_scheme_id, visual_mode_supported,
        LatexEditor, VisualStyle,
    };
    use crate::history::EditorMode;
    use gtk::prelude::*;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    fn editor_with_text(text: &str) -> LatexEditor {
        let editor = LatexEditor::new();
        editor.load_text(text);
        editor
    }

    fn code_mode_defers_visual_projection_and_history_notifications() {
        let source = "\\begin{document}\noriginal\n\\end{document}";
        let editor = editor_with_text(source);
        assert!(editor.runtime.borrow().visual_document.is_none());
        assert_eq!(editor.visual_buffer.char_count(), 0);

        let notifications = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = notifications.clone();
        editor.set_history_changed(move |_, _| count.set(count.get() + 1));
        let offset = source.find("original").unwrap() as i32;
        let mut cursor = editor.source_buffer.iter_at_offset(offset);
        editor.source_buffer.insert(&mut cursor, "a");
        let mut cursor = editor.source_buffer.iter_at_offset(offset + 1);
        editor.source_buffer.insert(&mut cursor, "b");
        assert_eq!(notifications.get(), 2);
        assert!(editor.runtime.borrow().visual_document.is_none());

        let edited = editor.text();
        editor.undo();
        assert!(editor.runtime.borrow().visual_document.is_none());
        assert_eq!(editor.visual_buffer.char_count(), 0);
        editor.redo();
        assert_eq!(editor.text(), edited);
        assert_eq!(editor.visual_buffer.char_count(), 0);

        editor.set_mode(EditorMode::Visual);
        assert!(super::buffer_text(&editor.visual_buffer).contains("aboriginal"));
        assert!(editor.runtime.borrow().visual_document.is_some());
        editor.set_mode(EditorMode::Code);
        assert!(editor.runtime.borrow().visual_document.is_none());
        assert_eq!(editor.visual_buffer.char_count(), 0);
        editor.set_mode(EditorMode::Visual);
        assert!(super::buffer_text(&editor.visual_buffer).contains("aboriginal"));
    }

    fn visual_edits_preserve_source_and_history() {
        let source = "\\documentclass{article}\n\\begin{document}\n\\section[Short]{Introdução}\nCafé \\textbf{forte} % nota\n\\custom[opt]{x}\n\\end{document}\n";
        let editor = editor_with_text(source);
        editor.set_mode(EditorMode::Visual);
        assert_eq!(editor.text(), source);
        assert!(!editor.dirty());
        let visual = editor.visual_buffer.clone();
        let text = super::buffer_text(&visual);
        let offset = text[..text.find("forte").unwrap()].chars().count() + 5;
        let mut cursor = visual.iter_at_offset(offset as i32);
        visual.insert(&mut cursor, " 😀 &");
        let edited = source.replace("forte}", "forte 😀 \\&}");
        assert_eq!(editor.text(), edited);
        assert!(editor.dirty());
        editor.undo();
        assert_eq!(editor.text(), source);
        assert!(!editor.dirty());
        editor.redo();
        assert_eq!(editor.text(), edited);
        editor.set_mode(EditorMode::Code);
        assert_eq!(editor.text(), edited);
        editor.source_buffer.set_text(source);
        editor.set_mode(EditorMode::Visual);
        assert!(super::buffer_text(&editor.visual_buffer).contains("Introdução"));
        assert!(!editor.dirty());
    }

    fn visual_toolbar_preserves_source() {
        let source =
            "\\begin{document}\n\\section[Short]{Título}\nCafé \\emph{forte} fim.\n\\end{document}";
        let editor = editor_with_text(source);
        editor.set_mode(EditorMode::Visual);
        let buffer = &editor.visual_buffer;
        let text = super::buffer_text(buffer);
        let start = text[..text.find("forte").unwrap()].chars().count();
        buffer.select_range(
            &buffer.iter_at_offset((start + 5) as i32),
            &buffer.iter_at_offset(start as i32),
        );
        editor.apply_format("bold").unwrap();
        assert_eq!(
            editor.text(),
            source.replace("\\emph{forte}", "\\textbf{\\emph{forte}}")
        );
        assert_eq!(editor.selected_text(), "forte");
        editor.apply_format("bold").unwrap();
        assert_eq!(editor.text(), source);
        editor.undo();
        assert!(editor.text().contains("\\textbf{\\emph{forte}}"));
        editor.redo();
        assert_eq!(editor.text(), source);

        let text = super::buffer_text(buffer);
        let title = text[..text.find("Título").unwrap()].chars().count();
        buffer.place_cursor(&buffer.iter_at_offset(title as i32));
        editor.apply_heading("subsection").unwrap();
        assert_eq!(editor.text(), source.replace("\\section", "\\subsection"));
        editor.apply_heading("normal").unwrap();
        assert_eq!(
            editor.text(),
            source.replace("\\section[Short]{Título}", "Título")
        );
    }

    fn visual_selection_actions_preserve_latex() {
        let source = "\\begin{document}\n\\textbf{Café \\& forte}\nOutro\n\\end{document}";
        let select = |editor: &LatexEditor, selected: &str| {
            let buffer = &editor.visual_buffer;
            let text = super::buffer_text(buffer);
            let start = text[..text.find(selected).unwrap()].chars().count();
            let end = start + selected.chars().count();
            buffer.select_range(
                &buffer.iter_at_offset(end as i32),
                &buffer.iter_at_offset(start as i32),
            );
        };
        let editor = editor_with_text(source);
        editor.set_mode(EditorMode::Visual);
        select(&editor, "Café & forte\nOutro");
        editor.insert_footnote();
        assert_eq!(
            editor.text(),
            source.replace(
                "\\textbf{Café \\& forte}\nOutro",
                "\\footnote{\\textbf{Café \\& forte}\nOutro}"
            )
        );
        editor.undo();
        assert_eq!(editor.text(), source);

        select(&editor, "Café & forte\nOutro");
        editor.insert_list("itemize").unwrap();
        assert_eq!(
            editor.text(),
            source.replace(
                "\\textbf{Café \\& forte}\nOutro",
                "\\begin{itemize}\n\\item \\textbf{Café \\& forte}\n\\item Outro\n\\end{itemize}"
            )
        );
        editor.undo();
        assert_eq!(editor.text(), source);

        select(&editor, "Café & forte\nOutro");
        editor.insert_comment();
        assert_eq!(
            editor.text(),
            source.replace(
                "\\textbf{Café \\& forte}\nOutro",
                "% \\textbf{Café \\& forte}\n% Outro"
            )
        );
        editor.undo();
        assert_eq!(editor.text(), source);
    }

    fn visual_elements_refresh_and_edit_without_touching_neighbors() {
        let source = "\\title{Título}\n\\begin{document}\n\\maketitle\nAntes \\cite[ver]{k} e $x^2$ depois.\n\\end{document}";
        let editor = editor_with_text(source);
        editor.set_mode(EditorMode::Visual);
        editor.set_citation_labels(std::collections::HashMap::from([(
            "k".to_owned(),
            "Silva, 2020".to_owned(),
        )]));
        assert_eq!(editor.text(), source);
        assert!(!editor.dirty());
        let projection = editor.runtime.borrow().visual_document.clone().unwrap();
        assert!(projection
            .text()
            .contains("Título\nAntes (Silva, 2020) e x² depois."));
        let citation = projection
            .spans()
            .iter()
            .find(|span| span.styles.contains(&VisualStyle::Citation))
            .unwrap();
        let edit = super::prepare_projected_edit(
            &editor.runtime.borrow(),
            source,
            citation.visible.clone(),
            r"\textcite{outro}",
            true,
        )
        .unwrap();
        editor.apply_visual_action(edit, None, "element:edit");
        assert_eq!(
            editor.text(),
            source.replace(r"\cite[ver]{k}", r"\textcite{outro}")
        );
        editor.undo();
        assert_eq!(editor.text(), source);
        assert!(!editor.dirty());
        let projection = editor.runtime.borrow().visual_document.clone().unwrap();
        let formula = projection
            .spans()
            .iter()
            .find(|span| span.styles.contains(&VisualStyle::Math))
            .unwrap();
        let edit = super::prepare_projected_edit(
            &editor.runtime.borrow(),
            source,
            formula.visible.clone(),
            "",
            true,
        )
        .unwrap();
        editor.apply_visual_action(edit, None, "element:delete");
        assert_eq!(editor.text(), source.replace("$x^2$", ""));
    }

    #[test]
    fn editor_interactions_preserve_search_mode_and_indentation_behavior() {
        gtk::init().expect("GTK must initialize for editor tests");

        code_mode_defers_visual_projection_and_history_notifications();
        visual_edits_preserve_source_and_history();
        visual_toolbar_preserves_source();
        visual_selection_actions_preserve_latex();
        visual_elements_refresh_and_edit_without_touching_neighbors();
        super::academic_tests::ieee_document_round_trip();

        let editor = editor_with_text("\\begin{document}\n  café $x\n\\end{document}");
        let context = gtk::glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(2);
        while editor.diagnostics_list.first_child().is_none() && Instant::now() < deadline {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(editor.diagnostics_revealer.reveals_child());
        let button = editor
            .diagnostics_list
            .first_child()
            .expect("syntax diagnostic should be listed")
            .downcast::<gtk::Button>()
            .expect("syntax diagnostic should be clickable");
        let location = format!("{} 2:", crate::i18n::gettext("Line"));
        assert!(button.label().unwrap().contains(&location));
        button.emit_clicked();
        let cursor = editor
            .source_buffer
            .iter_at_mark(&editor.source_buffer.get_insert());
        assert_eq!((cursor.line(), cursor.line_offset()), (1, 7));

        editor
            .source_buffer
            .set_text("\\begin{document}\n  café $x$\n\\end{document}");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !editor.diagnostics_heading.has_css_class("success") && Instant::now() < deadline {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(editor.diagnostics_revealer.reveals_child());
        assert!(editor.diagnostics_heading.has_css_class("success"));
        assert_eq!(
            editor.diagnostics_heading.text().as_str(),
            crate::i18n::gettext("The document appears ready to compile.")
        );
        assert!(editor.diagnostics_list.first_child().is_none());

        let editor = editor_with_text("\\begin{document}\noriginal\n\\end{document}");
        editor
            .source_buffer
            .set_text("\\begin{document}\nedited\n\\end{document}");
        let visual_text = editor
            .visual_buffer
            .text(
                &editor.visual_buffer.start_iter(),
                &editor.visual_buffer.end_iter(),
                true,
            )
            .to_string();
        assert!(visual_text.is_empty());
        assert!(editor.runtime.borrow().visual_document.is_none());

        editor.set_mode(EditorMode::Visual);

        let visual_text = editor
            .visual_buffer
            .text(
                &editor.visual_buffer.start_iter(),
                &editor.visual_buffer.end_iter(),
                true,
            )
            .to_string();
        assert!(visual_text.contains("edited"));

        let editor = editor_with_text("a a a");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        let start = buffer.iter_at_offset(2);
        let end = buffer.iter_at_offset(3);
        buffer.select_range(&end, &start);
        assert!(editor.search("a", false));
        assert_eq!(buffer.selection_bounds().unwrap().0.offset(), 0);

        let editor = editor_with_text("a a a");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        let start = buffer.iter_at_offset(2);
        let end = buffer.iter_at_offset(3);
        buffer.select_range(&start, &end);
        assert!(editor.search("a", true));
        assert_eq!(buffer.selection_bounds().unwrap().0.offset(), 4);

        let editor = editor_with_text("alpha beta");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        let start = buffer.iter_at_offset(0);
        let end = buffer.iter_at_offset(5);
        buffer.select_range(&end, &start);
        assert!(!editor.search("missing", true));
        assert!(buffer.selection_bounds().is_none());

        let editor = editor_with_text("a a a");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        let start = buffer.iter_at_offset(4);
        let end = buffer.iter_at_offset(5);
        buffer.select_range(&end, &start);
        assert!(editor.search_from_start("a", true));
        assert_eq!(buffer.selection_bounds().unwrap().0.offset(), 0);

        let editor = editor_with_text("content");
        for path in ["references.bib", "custom.sty"] {
            editor.set_file(Some(PathBuf::from(path)));
            editor.set_mode(EditorMode::Visual);
            assert_eq!(editor.mode(), EditorMode::Code, "{path}");
        }

        let editor = editor_with_text("alpha\nbeta");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        buffer.place_cursor(&buffer.iter_at_offset(8));
        editor.adjust_indent(true);
        assert_eq!(editor.text(), "alpha\n\\hspace{1em}beta");
        editor.undo();
        assert_eq!(editor.text(), "alpha\nbeta");

        let editor = editor_with_text("alpha\nbeta\ngamma");
        let buffer = editor.source_buffer.clone().upcast::<gtk::TextBuffer>();
        let start = buffer.iter_at_offset(1);
        let end = buffer.iter_at_offset(11);
        buffer.select_range(&end, &start);
        editor.adjust_indent(true);
        assert_eq!(
            editor.text(),
            "\\hspace{1em}alpha\n\\hspace{1em}beta\ngamma"
        );
        editor.undo();
        assert_eq!(editor.text(), "alpha\nbeta\ngamma");
    }

    #[test]
    fn visual_mode_policy_rejects_bibliography_and_style_files() {
        assert!(!visual_mode_supported(Some(Path::new("references.bib"))));
        assert!(!visual_mode_supported(Some(Path::new("custom.sty"))));
        assert!(visual_mode_supported(Some(Path::new("main.tex"))));
        assert!(visual_mode_supported(None));
    }

    #[test]
    fn visual_toolbar_handles_nested_formats_and_atomic_ranges() {
        use crate::latex::visual_document::{VisualDocument, VisualKind, VisualSpan, VisualStyle};

        let projection = VisualDocument::parse(r"\textbf{ab \emph{cd} e}");
        let updated = super::toggle_visual_format(&projection, 4..5, VisualStyle::Bold, "textbf")
            .expect("bold selection can be removed");
        let projection = VisualDocument::parse(&updated);
        assert_eq!(projection.text(), "ab cd e");
        let d = projection
            .spans()
            .iter()
            .find(|span| span.visible.contains(&4))
            .unwrap();
        assert!(d.styles.contains(&VisualStyle::Italic));
        assert!(!d.styles.contains(&VisualStyle::Bold));
        let e = projection
            .spans()
            .iter()
            .find(|span| span.visible.contains(&6))
            .unwrap();
        assert!(e.styles.contains(&VisualStyle::Bold));

        let projection = VisualDocument::parse(r"\textbf{ab} cd");
        let updated = super::wrap_visual_range(&projection, 1..4, "emph").unwrap();
        assert_eq!(VisualDocument::parse(&updated).text(), "ab cd");
        assert_eq!(
            super::surround_visual_range(&projection, 1..4, r"\footnote{", "}").unwrap(),
            r"\textbf{a}\footnote{\textbf{b} c}d"
        );
        let projection = VisualDocument::parse("\\textbf{um\ndois}");
        assert_eq!(
            super::list_visual_range(&projection, 0..7, "enumerate").unwrap(),
            "\\begin{enumerate}\n\\item \\textbf{um}\n\\item \\textbf{dois}\n\\end{enumerate}"
        );
        assert_eq!(
            super::comment_visual_lines(&projection, 0..7).unwrap(),
            "% \\textbf{um\n% dois}"
        );
        let atom = VisualSpan {
            source: 2..12,
            visible: 2..10,
            kind: VisualKind::Atomic,
            styles: vec![],
        };
        assert_eq!(super::expand_atomic_range(&[atom], 5..11), 2..11);
    }

    #[test]
    fn source_style_scheme_tracks_light_and_dark_mode() {
        assert_eq!(source_style_scheme_id(false), "Adwaita");
        assert_eq!(source_style_scheme_id(true), "Adwaita-dark");
    }

    #[test]
    fn indentation_transforms_nonblank_lines_with_latex_spacing_only() {
        assert_eq!(
            indent_line_text("texto", true),
            Some("\\hspace{1em}texto".into())
        );
        assert_eq!(indent_line_text("   ", true), None);
        assert_eq!(
            indent_line_text("\\hspace{1em}texto", false),
            Some("texto".into())
        );
        assert_eq!(indent_line_text(" texto", false), None);
    }

    #[test]
    fn indentation_line_range_uses_cursor_or_multiline_selection() {
        assert_eq!(indent_line_starts("alpha\nbeta", None, 8), vec![6]);
        assert_eq!(
            indent_line_starts("alpha\nbeta\ngamma", Some((1, 11)), 11),
            vec![0, 6]
        );
    }
}
