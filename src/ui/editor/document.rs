use super::*;

impl LatexEditor {
    /// Refresh citation previews without changing the source or its history.
    pub fn set_citation_labels(&self, labels: HashMap<String, String>) {
        if self.runtime.borrow().citation_labels == labels {
            return;
        }
        self.runtime.borrow_mut().citation_labels = labels;
        if self.mode() != EditorMode::Visual {
            return;
        }
        let source = self.text();
        let previous = self.runtime.borrow().visual_document.clone();
        let insert = self
            .visual_buffer
            .iter_at_mark(&self.visual_buffer.get_insert())
            .offset()
            .max(0) as usize;
        let bound = self
            .visual_buffer
            .iter_at_mark(&self.visual_buffer.selection_bound())
            .offset()
            .max(0) as usize;
        let positions = previous.as_ref().map(|projection| {
            (
                projection.source_offset_at(insert),
                projection.source_offset_at(bound),
            )
        });
        self.runtime.borrow_mut().synchronizing = true;
        let projection = render_visual(
            &source,
            &self.visual_buffer,
            &self.visual_view,
            &self.tags,
            &self.runtime,
        );
        if let (Some(projection), Some((Some(insert), Some(bound)))) = (&projection, positions) {
            let insert = projection.visible_offset_at(insert).unwrap_or(0);
            let bound = projection.visible_offset_at(bound).unwrap_or(0);
            self.visual_buffer.select_range(
                &self.visual_buffer.iter_at_offset(insert as i32),
                &self.visual_buffer.iter_at_offset(bound as i32),
            );
        }
        let mut runtime = self.runtime.borrow_mut();
        runtime.visual_document = projection;
        runtime.visual_refresh_pending = false;
        runtime.visual_cursor_after_edit = None;
        runtime.visual_entry_cursor = None;
        runtime.synchronizing = false;
    }

    pub fn text(&self) -> String {
        buffer_text(&self.source_buffer)
    }

    pub fn file(&self) -> Option<PathBuf> {
        self.runtime.borrow().file.clone()
    }

    pub fn dirty(&self) -> bool {
        self.runtime.borrow().dirty
    }

    pub fn mode(&self) -> EditorMode {
        self.runtime.borrow().mode
    }

    pub(super) fn refresh_syntax_diagnostics(&self) {
        schedule_syntax_check(
            &self.source_buffer,
            &self.source_view,
            &self.diagnostics_list,
            (&self.diagnostics_revealer, &self.diagnostics_heading),
            &self.syntax_error_tag,
            &self.diagnostics_timer,
            &self.runtime,
        );
    }

    pub fn set_dirty_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        *self.dirty_callback.borrow_mut() = Some(Box::new(callback));
    }

    pub fn set_history_changed<F: Fn(bool, bool) + 'static>(&self, callback: F) {
        *self.history_callback.borrow_mut() = Some(Box::new(callback));
        notify_history(&self.runtime, &self.history_callback);
    }

    pub fn set_file(&self, file: Option<PathBuf>) {
        self.runtime.borrow_mut().file = file.clone();
        let manager = sourceview5::LanguageManager::default();
        let language = match file.as_ref() {
            None => manager.language("latex"),
            Some(path) => path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .and_then(|extension| match extension.as_str() {
                    "bib" => manager.language("bibtex"),
                    "tex" | "cls" | "sty" => manager.language("latex"),
                    _ => None,
                }),
        };
        self.source_buffer.set_language(language.as_ref());
        self.refresh_syntax_diagnostics();
    }

    pub fn load_text(&self, text: &str) {
        {
            let mut runtime = self.runtime.borrow_mut();
            runtime.synchronizing = true;
            runtime.saved_text = text.to_owned();
            runtime.dirty = false;
            runtime.visual_entry_cursor = None;
            runtime.visual_refresh_pending = false;
            runtime.visual_cursor_after_edit = None;
            runtime.pending_visual_edit = None;
            runtime.mode = EditorMode::Code;
        }
        self.stack.set_visible_child_name("code");
        self.source_buffer.set_text(text);
        let projection = render_visual(
            text,
            &self.visual_buffer,
            &self.visual_view,
            &self.tags,
            &self.runtime,
        );
        self.runtime.borrow_mut().visual_document = projection;
        self.source_buffer
            .place_cursor(&self.source_buffer.start_iter());
        self.visual_buffer
            .place_cursor(&self.visual_buffer.start_iter());
        self.runtime.borrow_mut().synchronizing = false;
        self.runtime.borrow_mut().history = EditorHistory::new(snapshot(
            &self.source_buffer,
            &self.visual_buffer,
            EditorMode::Code,
        ));
        if let Some(callback) = self.dirty_callback.borrow().as_ref() {
            callback(false);
        }
        notify_history(&self.runtime, &self.history_callback);
        self.refresh_syntax_diagnostics();
    }

    pub fn mark_saved(&self, saved_text: &str) {
        let current_text = self.text();
        let changed = {
            let mut runtime = self.runtime.borrow_mut();
            runtime.saved_text = saved_text.to_owned();
            let dirty = current_text != saved_text;
            let changed = dirty != runtime.dirty;
            runtime.dirty = dirty;
            changed
        };
        if changed {
            if let Some(callback) = self.dirty_callback.borrow().as_ref() {
                callback(self.dirty());
            }
        }
    }

    pub fn set_mode(&self, mode: EditorMode) {
        if mode == EditorMode::Visual
            && !visual_mode_supported(self.runtime.borrow().file.as_deref())
        {
            return;
        }
        if mode == self.mode() {
            self.focus();
            return;
        }
        if mode == EditorMode::Visual {
            let source = self.text();
            let insert = self
                .source_buffer
                .iter_at_mark(&self.source_buffer.get_insert())
                .offset();
            let bound = self
                .source_buffer
                .iter_at_mark(&self.source_buffer.selection_bound())
                .offset();
            self.runtime.borrow_mut().synchronizing = true;
            let projection = render_visual(
                &source,
                &self.visual_buffer,
                &self.visual_view,
                &self.tags,
                &self.runtime,
            );
            if let Some(ref projection) = projection {
                let insert = visual_offset_for_source(&source, projection, insert.max(0) as usize);
                let bound = visual_offset_for_source(&source, projection, bound.max(0) as usize);
                self.visual_buffer.select_range(
                    &self.visual_buffer.iter_at_offset(insert as i32),
                    &self.visual_buffer.iter_at_offset(bound as i32),
                );
                self.runtime.borrow_mut().visual_entry_cursor = Some((insert, bound));
            }
            let mut runtime = self.runtime.borrow_mut();
            runtime.visual_document = projection;
            runtime.visual_refresh_pending = false;
            runtime.visual_cursor_after_edit = None;
            runtime.synchronizing = false;
        } else {
            let insert = self
                .visual_buffer
                .iter_at_mark(&self.visual_buffer.get_insert())
                .offset()
                .max(0) as usize;
            let bound = self
                .visual_buffer
                .iter_at_mark(&self.visual_buffer.selection_bound())
                .offset()
                .max(0) as usize;
            let source = self.text();
            let mut runtime = self.runtime.borrow_mut();
            if runtime.visual_entry_cursor != Some((insert, bound)) {
                if let Some(ref projection) = runtime.visual_document {
                    let display = buffer_text(&self.visual_buffer);
                    let insert = projected_offset(&display, projection.text(), insert);
                    let bound = projected_offset(&display, projection.text(), bound);
                    let insert = source_offset_for_visual(&source, projection, insert);
                    let bound = source_offset_for_visual(&source, projection, bound);
                    self.source_buffer.select_range(
                        &self.source_buffer.iter_at_offset(insert as i32),
                        &self.source_buffer.iter_at_offset(bound as i32),
                    );
                }
            }
            runtime.visual_entry_cursor = None;
            runtime.visual_refresh_pending = false;
            runtime.visual_cursor_after_edit = None;
        }
        self.runtime.borrow_mut().mode = mode;
        self.stack.set_visible_child_name(match mode {
            EditorMode::Code => "code",
            EditorMode::Visual => "visual",
        });
        self.refresh_syntax_diagnostics();
        self.focus();
    }

    pub(super) fn active_buffer(&self) -> TextBuffer {
        match self.mode() {
            EditorMode::Code => self.source_buffer.clone().upcast(),
            EditorMode::Visual => self.visual_buffer.clone(),
        }
    }
}
