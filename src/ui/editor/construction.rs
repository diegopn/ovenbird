use super::*;

impl Default for LatexEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl LatexEditor {
    pub fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let source_buffer = sourceview5::Buffer::new(None);
        source_buffer.set_enable_undo(false);
        source_buffer.set_highlight_syntax(true);
        let syntax_error_tag = TextTag::new(Some("latex-structural-error"));
        syntax_error_tag.set_underline(pango::Underline::Error);
        let error_color = gtk::gdk::RGBA::parse("#ff6b6b").expect("valid syntax error color");
        syntax_error_tag.set_underline_rgba(Some(&error_color));
        source_buffer.tag_table().add(&syntax_error_tag);
        let language_manager = sourceview5::LanguageManager::default();
        if let Some(language) = language_manager.language("latex") {
            source_buffer.set_language(Some(&language));
        }
        let style_manager = adw::StyleManager::default();
        apply_source_style_scheme(&source_buffer, style_manager.is_dark());
        let source_buffer_weak = source_buffer.downgrade();
        style_manager.connect_dark_notify(move |style_manager| {
            if let Some(source_buffer) = source_buffer_weak.upgrade() {
                apply_source_style_scheme(&source_buffer, style_manager.is_dark());
            }
        });
        let source_view = sourceview5::View::with_buffer(&source_buffer);
        source_view.set_monospace(true);
        source_view.set_show_line_numbers(true);
        source_view.set_show_line_marks(false);
        source_view.set_auto_indent(true);
        source_view.set_indent_width(4);
        source_view.set_tab_width(4);
        source_view.set_highlight_current_line(true);
        source_view.set_wrap_mode(gtk::WrapMode::WordChar);
        source_view.set_right_margin(25);
        source_view.add_css_class("source-view");

        let visual_buffer = TextBuffer::new(None);
        let visual_view = TextView::with_buffer(&visual_buffer);
        visual_view.set_wrap_mode(gtk::WrapMode::WordChar);
        visual_view.set_left_margin(24);
        visual_view.set_right_margin(24);
        visual_view.set_top_margin(20);
        visual_view.set_bottom_margin(20);
        visual_view.set_pixels_inside_wrap(2);
        visual_view.set_pixels_below_lines(3);
        visual_view.set_accepts_tab(false);
        visual_view.add_css_class("visual-document");
        let tags = Rc::new(create_tags(&visual_buffer));
        update_visual_colors(&tags, style_manager.is_dark());
        {
            let tags = Rc::downgrade(&tags);
            style_manager.connect_dark_notify(move |manager| {
                if let Some(tags) = tags.upgrade() {
                    update_visual_colors(&tags, manager.is_dark());
                }
            });
        }

        let source_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .child(&source_view)
            .hexpand(true)
            .vexpand(true)
            .build();
        let visual_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .child(&visual_view)
            .hexpand(true)
            .vexpand(true)
            .build();
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .hexpand(true)
            .vexpand(true)
            .build();
        stack.add_named(&source_scroll, Some("code"));
        stack.add_named(&visual_scroll, Some("visual"));
        root.append(&stack);

        let diagnostics_list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let diagnostics_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .max_content_height(132)
            .propagate_natural_height(true)
            .child(&diagnostics_list)
            .build();
        let diagnostics_panel = gtk::Box::new(gtk::Orientation::Vertical, 4);
        diagnostics_panel.add_css_class("latex-diagnostics");
        let diagnostics_heading =
            gtk::Label::new(Some(&crate::i18n::gettext("Checking document…")));
        diagnostics_heading.set_halign(gtk::Align::Start);
        diagnostics_heading.set_wrap(true);
        diagnostics_heading.set_xalign(0.0);
        diagnostics_heading.add_css_class("heading");
        diagnostics_panel.append(&diagnostics_heading);
        diagnostics_panel.append(&diagnostics_scroll);
        let diagnostics_revealer = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .transition_duration(120)
            .reveal_child(true)
            .child(&diagnostics_panel)
            .build();
        let diagnostics_timer: SyntaxTimer = Rc::new(RefCell::new(None));
        root.append(&diagnostics_revealer);

        let empty = EditorState {
            source: String::new(),
            source_cursor: 0,
            visual_cursor: 0,
            mode: EditorMode::Code,
        };
        let runtime = Rc::new(RefCell::new(Runtime {
            file: None,
            saved_text: String::new(),
            dirty: false,
            synchronizing: false,
            visual_document: None,
            citation_labels: HashMap::new(),
            pending_visual_edit: None,
            visual_refresh_pending: false,
            visual_cursor_after_edit: None,
            visual_entry_cursor: None,
            mode: EditorMode::Code,
            history: EditorHistory::new(empty),
        }));
        let dirty_callback: DirtyCallback = Rc::new(RefCell::new(None));
        let history_callback: HistoryCallback = Rc::new(RefCell::new(None));

        {
            let runtime = runtime.clone();
            let visual_buffer = visual_buffer.clone();
            let visual_view = visual_view.clone();
            let tags = tags.clone();
            let source_view_weak = source_view.downgrade();
            let diagnostics_list_weak = diagnostics_list.downgrade();
            let diagnostics_revealer_weak = diagnostics_revealer.downgrade();
            let diagnostics_heading_weak = diagnostics_heading.downgrade();
            let syntax_error_tag_weak = syntax_error_tag.downgrade();
            let diagnostics_timer = diagnostics_timer.clone();
            let dirty_callback = dirty_callback.clone();
            let history_callback = history_callback.clone();
            source_buffer.connect_changed(move |buffer| {
                if runtime.borrow().synchronizing {
                    return;
                }
                let text = buffer_text(buffer);
                let mode = runtime.borrow().mode;
                if mode == EditorMode::Visual {
                    runtime.borrow_mut().synchronizing = true;
                    let projection =
                        render_visual(&text, &visual_buffer, &visual_view, &tags, &runtime);
                    let mut state = runtime.borrow_mut();
                    state.visual_document = projection;
                    state.visual_refresh_pending = false;
                    state.visual_cursor_after_edit = None;
                    state.synchronizing = false;
                }
                update_dirty(&runtime, &text, &dirty_callback);
                let history_changed = record_history_with_text(
                    &runtime,
                    buffer,
                    &visual_buffer,
                    text,
                    match mode {
                        EditorMode::Code => "typing:code",
                        EditorMode::Visual => "typing:visual",
                    },
                );
                if history_changed {
                    notify_history(&runtime, &history_callback);
                }
                if let (Some(view), Some(list), Some(revealer), Some(heading), Some(error_tag)) = (
                    source_view_weak.upgrade(),
                    diagnostics_list_weak.upgrade(),
                    diagnostics_revealer_weak.upgrade(),
                    diagnostics_heading_weak.upgrade(),
                    syntax_error_tag_weak.upgrade(),
                ) {
                    schedule_syntax_check(
                        buffer,
                        &view,
                        &list,
                        (&revealer, &heading),
                        &error_tag,
                        &diagnostics_timer,
                        &runtime,
                    );
                }
            });
        }
        let finish_visual_input = {
            let runtime = runtime.clone();
            let source_buffer = source_buffer.downgrade();
            let visual_buffer = visual_buffer.downgrade();
            let visual_view = visual_view.downgrade();
            let tags = tags.clone();
            let source_view_weak = source_view.downgrade();
            let diagnostics_list_weak = diagnostics_list.downgrade();
            let diagnostics_revealer_weak = diagnostics_revealer.downgrade();
            let diagnostics_heading_weak = diagnostics_heading.downgrade();
            let syntax_error_tag_weak = syntax_error_tag.downgrade();
            let diagnostics_timer = diagnostics_timer.clone();
            let dirty_callback = dirty_callback.clone();
            let history_callback = history_callback.clone();
            Rc::new(move |edit: VisualEdit| {
                let (Some(source_buffer), Some(visual_buffer), Some(visual_view)) = (
                    source_buffer.upgrade(),
                    visual_buffer.upgrade(),
                    visual_view.upgrade(),
                ) else {
                    return;
                };
                let cursor = commit_visual_edit(&edit, &runtime, &source_buffer);
                update_dirty(&runtime, &edit.source, &dirty_callback);
                record_visual_history(
                    &runtime,
                    &source_buffer,
                    &edit.source,
                    cursor,
                    "typing:visual",
                );
                notify_history(&runtime, &history_callback);
                queue_visual_refresh(
                    &runtime,
                    &source_buffer,
                    &visual_buffer,
                    &visual_view,
                    &tags,
                );
                if let (Some(view), Some(list), Some(revealer), Some(heading), Some(error_tag)) = (
                    source_view_weak.upgrade(),
                    diagnostics_list_weak.upgrade(),
                    diagnostics_revealer_weak.upgrade(),
                    diagnostics_heading_weak.upgrade(),
                    syntax_error_tag_weak.upgrade(),
                ) {
                    schedule_syntax_check(
                        &source_buffer,
                        &view,
                        &list,
                        (&revealer, &heading),
                        &error_tag,
                        &diagnostics_timer,
                        &runtime,
                    );
                }
            })
        };
        install_visual_element_popover(
            &visual_view,
            &source_buffer,
            &runtime,
            finish_visual_input.clone(),
        );
        {
            let runtime = runtime.clone();
            let source_buffer = source_buffer.downgrade();
            visual_buffer.connect_insert_text(move |buffer, location, text| {
                if runtime.borrow().synchronizing {
                    return;
                }
                let Some(source_buffer) = source_buffer.upgrade() else {
                    buffer.stop_signal_emission_by_name("insert-text");
                    return;
                };
                let offset = location.offset().max(0) as usize;
                let edit = prepare_visual_edit(
                    &runtime.borrow(),
                    &buffer_text(&source_buffer),
                    &buffer_text(buffer),
                    offset..offset,
                    text,
                    false,
                );
                if let Some(edit) = edit {
                    runtime.borrow_mut().pending_visual_edit = Some(edit);
                } else {
                    buffer.stop_signal_emission_by_name("insert-text");
                }
            });
        }
        {
            let runtime = runtime.clone();
            let source_buffer = source_buffer.downgrade();
            let finish_visual_input = finish_visual_input.clone();
            visual_buffer.connect_delete_range(move |buffer, start, end| {
                if runtime.borrow().synchronizing {
                    return;
                }
                let Some(source_buffer) = source_buffer.upgrade() else {
                    buffer.stop_signal_emission_by_name("delete-range");
                    return;
                };
                let range = start.offset().max(0) as usize..end.offset().max(0) as usize;
                let display = buffer_text(buffer);
                let projection = runtime.borrow().visual_document.clone();
                if let Some(projection) = projection {
                    let mapped = projected_offset(&display, projection.text(), range.start)
                        ..projected_offset(&display, projection.text(), range.end);
                    let expanded = expand_atomic_range(projection.spans(), mapped.clone());
                    if expanded != mapped {
                        buffer.stop_signal_emission_by_name("delete-range");
                        let edit = prepare_projected_edit(
                            &runtime.borrow(),
                            &buffer_text(&source_buffer),
                            expanded,
                            "",
                            false,
                        );
                        if let Some(edit) = edit {
                            finish_visual_input(edit);
                        }
                        return;
                    }
                }
                let edit = prepare_visual_edit(
                    &runtime.borrow(),
                    &buffer_text(&source_buffer),
                    &display,
                    range,
                    "",
                    false,
                );
                if let Some(edit) = edit {
                    runtime.borrow_mut().pending_visual_edit = Some(edit);
                } else {
                    buffer.stop_signal_emission_by_name("delete-range");
                }
            });
        }
        {
            let runtime = runtime.clone();
            visual_buffer.connect_changed(move |_| {
                if runtime.borrow().synchronizing {
                    return;
                }
                let edit = runtime.borrow_mut().pending_visual_edit.take();
                if let Some(edit) = edit {
                    finish_visual_input(edit);
                }
            });
        }

        let editor = Self {
            root,
            source_buffer,
            source_view,
            visual_buffer,
            visual_view,
            stack,
            runtime,
            tags,
            dirty_callback,
            history_callback,
            diagnostics_revealer,
            diagnostics_heading,
            diagnostics_list,
            syntax_error_tag,
            diagnostics_timer,
        };
        editor.load_text(&Self::new_document_text());
        editor
    }

    pub fn new_document_text() -> String {
        format!(
            "\\documentclass{{article}}\n\\usepackage[utf8]{{inputenc}}\n\\usepackage{{graphicx}}\n\\usepackage{{hyperref}}\n\\title{{{}}}\n\\author{{}}\n\\date{{\\today}}\n\n\\begin{{document}}\n\\maketitle\n\n\\section{{{}}}\n{}\n\n\\bibliographystyle{{plain}}\n\\bibliography{{references}}\n\\end{{document}}\n",
            crate::i18n::gettext("New document"),
            crate::i18n::gettext("Introduction"),
            crate::i18n::gettext("Start writing here."),
        )
    }
}
