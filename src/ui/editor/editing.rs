use super::*;

impl LatexEditor {
    pub fn selected_text(&self) -> String {
        let buffer = self.active_buffer();
        buffer
            .selection_bounds()
            .map(|(start, end)| buffer.text(&start, &end, true).to_string())
            .unwrap_or_default()
    }

    pub fn insert_latex(&self, insertion: &LatexInsertion, group: &str) {
        let buffer = self.active_buffer();
        let Some((start, end)) = buffer.selection_bounds() else {
            let insert = buffer.iter_at_mark(&buffer.get_insert());
            let start = insert;
            let end = start;
            self.apply_insertion(&buffer, &start, &end, insertion, group);
            return;
        };
        self.apply_insertion(&buffer, &start, &end, insertion, group);
    }

    /// Wrap the original LaTeX behind a visual selection, including its formatting.
    /// Returns true when a visual selection was handled.
    pub fn wrap_visual_selection(&self, prefix: &str, suffix: &str, group: &str) -> bool {
        if self.mode() != EditorMode::Visual {
            return false;
        }
        let Some((start, end)) = self.visual_buffer.selection_bounds() else {
            return false;
        };
        let range = start.offset().max(0) as usize..end.offset().max(0) as usize;
        let body = self
            .runtime
            .borrow()
            .visual_document
            .as_ref()
            .and_then(|projection| {
                surround_visual_range(projection, range.clone(), prefix, suffix)
            });
        if let Some(body) = body {
            self.apply_visual_body(body, range.start, range.start, group);
        }
        true
    }

    pub fn insert_list(&self, kind: &str) -> Result<(), String> {
        let selected = self.selected_text();
        let insertion = commands::create_list_snippet(kind, &selected)?;
        if self.mode() == EditorMode::Visual && !selected.is_empty() {
            if kind == "quote" {
                self.wrap_visual_selection("\\begin{quote}\n", "\n\\end{quote}", "insert:quote");
                return Ok(());
            }
            if let Some((start, end)) = self.visual_buffer.selection_bounds() {
                let range = start.offset().max(0) as usize..end.offset().max(0) as usize;
                let body = self
                    .runtime
                    .borrow()
                    .visual_document
                    .as_ref()
                    .and_then(|projection| list_visual_range(projection, range.clone(), kind));
                if let Some(body) = body {
                    self.apply_visual_body(
                        body,
                        range.start,
                        range.start,
                        &format!("insert:{kind}"),
                    );
                }
            }
        } else {
            self.insert_latex(&insertion, &format!("insert:{kind}"));
        }
        Ok(())
    }

    pub(super) fn apply_insertion(
        &self,
        buffer: &TextBuffer,
        start: &gtk::TextIter,
        end: &gtk::TextIter,
        insertion: &LatexInsertion,
        group: &str,
    ) {
        let base = start.offset().max(0) as usize;
        if self.mode() == EditorMode::Visual {
            let range = base..end.offset().max(0) as usize;
            let edit = prepare_visual_edit(
                &self.runtime.borrow(),
                &self.text(),
                &buffer_text(buffer),
                range,
                &insertion.text,
                true,
            );
            if let Some(mut edit) = edit {
                let start = edit
                    .source_cursor
                    .saturating_sub(character_count(&insertion.text));
                edit.source_cursor = start
                    + insertion
                        .cursor_offset
                        .min(character_count(&insertion.text));
                let selection = insertion.selection.map(|(a, b)| (start + a, start + b));
                self.apply_visual_action(edit, selection, group);
            }
            return;
        }
        let mut start = *start;
        let mut end = *end;
        self.runtime.borrow_mut().synchronizing = true;
        buffer.delete(&mut start, &mut end);
        let mut insert_at = buffer.iter_at_offset(base as i32);
        buffer.insert(&mut insert_at, &insertion.text);
        if let Some((selection_start, selection_end)) = insertion.selection {
            if selection_end > selection_start {
                let selected_start = buffer.iter_at_offset((base + selection_start) as i32);
                let selected_end = buffer.iter_at_offset((base + selection_end) as i32);
                buffer.select_range(&selected_end, &selected_start);
            }
        } else {
            let cursor = (base
                + insertion
                    .cursor_offset
                    .min(character_count(&insertion.text))) as i32;
            buffer.place_cursor(&buffer.iter_at_offset(cursor));
        }
        self.runtime.borrow_mut().synchronizing = false;
        self.finish_edit(group);
    }

    pub(super) fn finish_edit(&self, group: &str) {
        let text = self.text();
        update_dirty(&self.runtime, &text, &self.dirty_callback);
        record_history(
            &self.runtime,
            &self.source_buffer,
            &self.visual_buffer,
            group,
        );
        notify_history(&self.runtime, &self.history_callback);
        self.refresh_syntax_diagnostics();
    }

    pub(super) fn apply_visual_action(
        &self,
        edit: VisualEdit,
        source_selection: Option<(usize, usize)>,
        group: &str,
    ) {
        let cursor = commit_visual_edit(&edit, &self.runtime, &self.source_buffer);
        self.runtime.borrow_mut().synchronizing = true;
        let projection = render_visual(
            &edit.source,
            &self.visual_buffer,
            &self.visual_view,
            &self.tags,
            &self.runtime,
        );
        if let Some(ref projection) = projection {
            if let Some((start, end)) = source_selection {
                let start = visual_offset_for_source(&edit.source, projection, start);
                let end = visual_offset_for_source(&edit.source, projection, end);
                self.visual_buffer.select_range(
                    &self.visual_buffer.iter_at_offset(end as i32),
                    &self.visual_buffer.iter_at_offset(start as i32),
                );
            } else {
                self.visual_buffer
                    .place_cursor(&self.visual_buffer.iter_at_offset(cursor as i32));
            }
        }
        {
            let mut runtime = self.runtime.borrow_mut();
            runtime.visual_document = projection;
            runtime.visual_refresh_pending = false;
            runtime.visual_cursor_after_edit = None;
            runtime.synchronizing = false;
        }
        update_dirty(&self.runtime, &edit.source, &self.dirty_callback);
        record_visual_history(
            &self.runtime,
            &self.source_buffer,
            &edit.source,
            cursor,
            group,
        );
        notify_history(&self.runtime, &self.history_callback);
        self.refresh_syntax_diagnostics();
    }

    pub(super) fn apply_visual_body(&self, body: String, insert: usize, bound: usize, group: &str) {
        let document = latex::split_document(&self.text());
        let source = format!("{}{}{}", document.preamble, body, document.ending);
        let projection = self.runtime.borrow().project(&document.preamble, &body);
        let source_cursor = source_offset_for_visual(&source, &projection, insert);
        let source_bound = source_offset_for_visual(&source, &projection, bound);
        let selection = (source_cursor != source_bound).then_some((source_bound, source_cursor));
        self.apply_visual_action(
            VisualEdit {
                source,
                source_cursor,
            },
            selection,
            group,
        );
    }

    pub fn apply_format(&self, name: &str) -> Result<(), String> {
        let selected = self.selected_text();
        let insertion = commands::create_inline_command(name, &selected)?;
        if self.mode() == EditorMode::Visual && !selected.is_empty() {
            let style = match name {
                "bold" => VisualStyle::Bold,
                "italic" => VisualStyle::Italic,
                "underline" => VisualStyle::Underline,
                "monospace" => VisualStyle::Monospace,
                _ => return Ok(()),
            };
            let command = match name {
                "bold" => "textbf",
                "italic" => "emph",
                "underline" => "underline",
                _ => "texttt",
            };
            let (start, end) = self.visual_buffer.selection_bounds().unwrap();
            let start = start.offset().max(0) as usize;
            let end = end.offset().max(0) as usize;
            let body = self
                .runtime
                .borrow()
                .visual_document
                .as_ref()
                .and_then(|projection| {
                    toggle_visual_format(projection, start..end, style, command)
                });
            if let Some(body) = body {
                self.apply_visual_body(body, end, start, &format!("toolbar:{name}"));
            }
        } else {
            self.insert_latex(&insertion, &format!("toolbar:{name}"));
        }
        Ok(())
    }

    pub fn apply_heading(&self, style: &str) -> Result<(), String> {
        let insertion = commands::create_heading_command(style, &self.selected_text())?;
        if self.mode() != EditorMode::Visual {
            if style != "normal" || !self.selected_text().is_empty() {
                self.insert_latex(&insertion, &format!("toolbar:heading:{style}"));
            }
            return Ok(());
        }
        let buffer = &self.visual_buffer;
        let (start, end) = buffer.selection_bounds().unwrap_or_else(|| {
            let mut start = buffer.iter_at_mark(&buffer.get_insert());
            start.set_line_offset(0);
            let mut end = start;
            end.forward_to_line_end();
            (start, end)
        });
        let start = start.offset().max(0) as usize;
        let end = end.offset().max(0) as usize;
        if start == end {
            if style != "normal" {
                self.insert_latex(&insertion, &format!("toolbar:heading:{style}"));
            }
            return Ok(());
        }
        let body = self
            .runtime
            .borrow()
            .visual_document
            .as_ref()
            .and_then(|projection| set_visual_heading(projection, start..end, style));
        if let Some(body) = body {
            self.apply_visual_body(body, end, start, &format!("toolbar:heading:{style}"));
        }
        Ok(())
    }

    pub fn insert_at_cursor(&self, snippet: &str, cursor_offset: usize, group: &str) {
        let buffer = self.active_buffer();
        if let Some((_start, end)) = buffer.selection_bounds() {
            buffer.place_cursor(&end);
        }
        self.insert_latex(
            &LatexInsertion {
                text: snippet.to_owned(),
                cursor_offset,
                selection: None,
            },
            group,
        );
    }

    pub fn insert_source_at_offset(&self, snippet: &str, offset: usize, group: &str) {
        let source = self.text();
        let offset = offset.min(character_count(&source));
        let visual_cursor = (self.mode() == EditorMode::Visual).then(|| {
            self.visual_buffer
                .iter_at_mark(&self.visual_buffer.get_insert())
                .offset()
                .max(0) as usize
        });
        let mut insert_at = self.source_buffer.iter_at_offset(offset as i32);
        self.runtime.borrow_mut().synchronizing = true;
        self.source_buffer.insert(&mut insert_at, snippet);
        let updated = self.text();
        if let Some(cursor) = visual_cursor {
            let projection = render_visual(
                &updated,
                &self.visual_buffer,
                &self.visual_view,
                &self.tags,
                &self.runtime,
            );
            self.runtime.borrow_mut().visual_document = projection;
            self.runtime.borrow_mut().visual_refresh_pending = false;
            self.runtime.borrow_mut().visual_cursor_after_edit = None;
            self.runtime.borrow_mut().visual_entry_cursor = None;
            let visual_length = character_count(&buffer_text(&self.visual_buffer));
            self.visual_buffer.place_cursor(
                &self
                    .visual_buffer
                    .iter_at_offset(cursor.min(visual_length) as i32),
            );
        }
        self.runtime.borrow_mut().synchronizing = false;
        update_dirty(&self.runtime, &updated, &self.dirty_callback);
        record_history_with_text(
            &self.runtime,
            &self.source_buffer,
            &self.visual_buffer,
            &updated,
            group,
        );
        notify_history(&self.runtime, &self.history_callback);
    }

    pub fn insert_comment(&self) {
        if self.mode() == EditorMode::Visual {
            let buffer = &self.visual_buffer;
            let (start, end) = buffer.selection_bounds().unwrap_or_else(|| {
                let cursor = buffer.iter_at_mark(&buffer.get_insert());
                (cursor, cursor)
            });
            let range = start.offset().max(0) as usize..end.offset().max(0) as usize;
            let body = self
                .runtime
                .borrow()
                .visual_document
                .as_ref()
                .and_then(|projection| comment_visual_lines(projection, range.clone()));
            if let Some(body) = body {
                self.apply_visual_body(body, range.start, range.start, "insert:comment");
            }
            return;
        }
        let selected = self.selected_text();
        let comment = if selected.is_empty() {
            "% ".to_owned()
        } else {
            selected
                .lines()
                .map(|line| {
                    if line.is_empty() {
                        "%".to_owned()
                    } else {
                        format!("% {line}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let length = character_count(&comment);
        self.insert_at_cursor(&comment, length, "insert:comment");
    }

    pub fn insert_footnote(&self) {
        if self.wrap_visual_selection("\\footnote{", "}", "insert:footnote") {
            return;
        }
        let selected = self.selected_text();
        let insertion = if selected.is_empty() {
            LatexInsertion {
                text: "\\footnote{}".to_owned(),
                cursor_offset: 10,
                selection: None,
            }
        } else {
            let text = format!("\\footnote{{{selected}}}");
            let cursor_offset = character_count(&text);
            LatexInsertion {
                text,
                cursor_offset,
                selection: None,
            }
        };
        self.insert_latex(&insertion, "insert:footnote");
    }
}
