use super::*;

pub(super) fn record_visual_history(
    runtime: &Rc<RefCell<Runtime>>,
    source: &sourceview5::Buffer,
    text: &str,
    cursor: usize,
    group: &str,
) {
    let state = EditorState {
        source: text.to_owned(),
        source_cursor: source.iter_at_mark(&source.get_insert()).offset().max(0) as usize,
        visual_cursor: cursor,
        mode: EditorMode::Visual,
    };
    runtime.borrow_mut().history.record(
        state,
        group.starts_with("typing:").then_some(group),
        Instant::now(),
    );
}

impl LatexEditor {
    pub fn adjust_indent(&self, increase: bool) {
        let buffer = self.active_buffer();
        let text = buffer_text(&buffer);
        let selection = buffer
            .selection_bounds()
            .map(|(start, end)| (start.offset().max(0) as usize, end.offset().max(0) as usize));
        let cursor = buffer.iter_at_mark(&buffer.get_insert()).offset().max(0) as usize;
        let line_starts = indent_line_starts(&text, selection, cursor);
        if line_starts.is_empty() {
            return;
        }

        if self.mode() == EditorMode::Visual {
            let Some(projection) = self.runtime.borrow().visual_document.clone() else {
                return;
            };
            let insert = buffer.iter_at_mark(&buffer.get_insert()).offset().max(0) as usize;
            let bound = buffer
                .iter_at_mark(&buffer.selection_bound())
                .offset()
                .max(0) as usize;
            let mut body = projection.source().to_owned();
            let preamble = latex::split_document(&self.text()).preamble;
            let mut changes = Vec::new();
            let length = character_count(INDENT_PREFIX);
            for offset in line_starts.into_iter().rev() {
                let line: String = text
                    .chars()
                    .skip(offset)
                    .take_while(|ch| *ch != '\n')
                    .collect();
                if indent_line_text(&line, increase).is_none() {
                    continue;
                }
                let projection = self.runtime.borrow().project(&preamble, &body);
                let range = if increase {
                    offset..offset
                } else {
                    offset..offset + length
                };
                let Ok(updated) =
                    projection.replace_latex(range, if increase { INDENT_PREFIX } else { "" })
                else {
                    continue;
                };
                body = updated;
                changes.push(offset);
            }
            if !changes.is_empty() {
                let translate = |mut position: usize| {
                    for &offset in &changes {
                        if increase && position >= offset {
                            position += length;
                        } else if !increase && position > offset {
                            position -= (position - offset).min(length);
                        }
                    }
                    position
                };
                self.apply_visual_body(
                    body,
                    translate(insert),
                    translate(bound),
                    if increase {
                        "toolbar:indent-increase"
                    } else {
                        "toolbar:indent-decrease"
                    },
                );
            }
            return;
        }

        let mut changed = false;
        self.runtime.borrow_mut().synchronizing = true;
        for offset in line_starts.into_iter().rev() {
            let start = buffer.iter_at_offset(offset as i32);
            let mut line_end = start;
            line_end.forward_to_line_end();
            let line = buffer.text(&start, &line_end, true).to_string();
            let Some(transformed) = indent_line_text(&line, increase) else {
                continue;
            };
            if transformed == line {
                continue;
            }

            if increase {
                let mut insert_at = start;
                buffer.insert(&mut insert_at, INDENT_PREFIX);
            } else {
                let mut delete_start = start;
                let mut delete_end =
                    buffer.iter_at_offset((offset + character_count(INDENT_PREFIX)) as i32);
                buffer.delete(&mut delete_start, &mut delete_end);
            }
            changed = true;
        }
        self.runtime.borrow_mut().synchronizing = false;
        if changed {
            self.finish_edit(if increase {
                "toolbar:indent-increase"
            } else {
                "toolbar:indent-decrease"
            });
        }
    }

    pub fn undo(&self) {
        self.restore_history(false);
    }

    pub fn redo(&self) {
        self.restore_history(true);
    }

    pub(super) fn restore_history(&self, redo: bool) {
        let state = {
            let mut runtime = self.runtime.borrow_mut();
            if redo {
                runtime.history.redo().cloned()
            } else {
                runtime.history.undo().cloned()
            }
        };
        let Some(state) = state else {
            return;
        };
        self.runtime.borrow_mut().synchronizing = true;
        self.source_buffer.set_text(&state.source);
        let visual_mode = self.mode() == EditorMode::Visual;
        let projection = if visual_mode {
            render_visual(
                &state.source,
                &self.visual_buffer,
                &self.visual_view,
                &self.tags,
                &self.runtime,
            )
        } else {
            discard_visual(&self.visual_buffer, &self.runtime);
            None
        };
        let source_length = self.source_buffer.char_count().max(0) as usize;
        self.source_buffer.place_cursor(
            &self
                .source_buffer
                .iter_at_offset(state.source_cursor.min(source_length) as i32),
        );
        if visual_mode {
            let cursor = if state.mode == EditorMode::Visual {
                state.visual_cursor
            } else {
                projection.as_ref().map_or(0, |projection| {
                    visual_offset_for_source(&state.source, projection, state.source_cursor)
                })
            };
            let length = self.visual_buffer.char_count().max(0) as usize;
            self.visual_buffer
                .place_cursor(&self.visual_buffer.iter_at_offset(cursor.min(length) as i32));
        }
        let mut runtime = self.runtime.borrow_mut();
        runtime.visual_document = projection;
        runtime.visual_refresh_pending = false;
        runtime.visual_cursor_after_edit = None;
        runtime.visual_entry_cursor = None;
        runtime.pending_visual_edit = None;
        runtime.synchronizing = false;
        drop(runtime);
        update_dirty(&self.runtime, &state.source, &self.dirty_callback);
        notify_history(&self.runtime, &self.history_callback);
        self.refresh_syntax_diagnostics();
    }

    pub fn focus(&self) {
        match self.mode() {
            EditorMode::Code => self.source_view.grab_focus(),
            EditorMode::Visual if self.visual_view.is_editable() => self.visual_view.grab_focus(),
            EditorMode::Visual => self.source_view.grab_focus(),
        };
    }
}
