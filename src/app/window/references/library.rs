use super::*;

pub(in crate::app::window) fn load_library_async(state: &Rc<State>) {
    if state.library_ui.library_loading.replace(true) {
        return;
    }
    state.library_ui.library_load_error.borrow_mut().take();
    refresh_library(state);
    refresh_tags(state);
    refresh_authors(state);
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        let result = LocalLibrary::open().map_err(|error| error.to_string());
        let _ = sender.send(result);
    });
    let state = state.clone();
    receive_result(receiver, move |result| match result {
        Ok(library) => {
            state.library_ui.library_loading.set(false);
            *state.library.borrow_mut() = library;
            refresh_visual_citation_labels(&state);
            state.library_ui.library_ready.set(true);
            state.library_ui.author_reference_counts.borrow_mut().take();
            refresh_reference_filter_options(&state);
            refresh_library(&state);
            refresh_tags(&state);
            refresh_authors(&state);
        }
        Err(error) => {
            state.library_ui.library_loading.set(false);
            *state.library_ui.library_load_error.borrow_mut() = Some(error.clone());
            show_toast(
                &state,
                &format!("{}: {error}", tr("Could not load the local library")),
            );
            refresh_library(&state);
            refresh_tags(&state);
            refresh_authors(&state);
        }
    });
}

pub(in crate::app::window) fn persist_library_async(
    state: Rc<State>,
    updated: LocalLibrary,
    success_message: String,
) {
    if !state.library_ui.library_ready.get() || state.library_ui.library_busy.replace(true) {
        show_toast(
            &state,
            &tr("The local library is busy. Try again in a moment."),
        );
        return;
    }
    state.editor_ui.status.set_label(&tr("Saving references…"));
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        let result = updated.save().map_err(|error| error.to_string());
        let _ = sender.send((result, updated));
    });
    receive_result(receiver, move |(result, updated)| {
        state.library_ui.library_busy.set(false);
        state.editor_ui.status.set_label(&tr("Ready"));
        match result {
            Ok(()) => {
                *state.library.borrow_mut() = updated;
                refresh_visual_citation_labels(&state);
                state.library_ui.author_reference_counts.borrow_mut().take();
                refresh_reference_filter_options(&state);
                refresh_library(&state);
                refresh_tags(&state);
                refresh_authors(&state);
                show_toast(&state, &success_message);
            }
            Err(error) => show_toast(
                &state,
                &format!("{}: {error}", tr("Could not save the local library")),
            ),
        }
    });
}

pub(in crate::app::window) fn library_is_ready(state: &Rc<State>) -> bool {
    if !state.library_ui.library_ready.get() {
        show_toast(state, &tr("The local library is still loading."));
        return false;
    }
    if state.library_ui.library_busy.get() {
        show_toast(
            state,
            &tr("The local library is busy. Try again in a moment."),
        );
        return false;
    }
    true
}

fn refresh_reference_filter_options(state: &State) {
    let library = state.library.borrow();
    let mut filter_options = reference_filter_values(&library.bibliography.entries);
    filter_options.authors =
        reference_filter_author_names(&filter_options.authors, &library.authors);
    filter_options.tags.extend(library.tags.iter().cloned());
    filter_options.tags = sorted_reference_values(filter_options.tags);
    state.library_ui.library_filters_updating.set(true);
    set_reference_filter_options(
        &state.library_ui.reference_filters.author,
        &tr("All authors"),
        filter_options.authors,
    );
    set_reference_filter_options(
        &state.library_ui.reference_filters.year,
        &tr("All years"),
        filter_options.years,
    );
    set_reference_filter_options(
        &state.library_ui.reference_filters.tag,
        &tr("All tags"),
        filter_options.tags,
    );
    set_reference_filter_options(
        &state.library_ui.reference_filters.kind,
        &tr("All types"),
        filter_options.kinds,
    );
    state.library_ui.library_filters_updating.set(false);
}

pub(in crate::app::window) fn refresh_library(state: &Rc<State>) {
    if !state.library_ui.library_ready.get() {
        if let Some(error) = state.library_ui.library_load_error.borrow().as_ref() {
            set_reference_list_message(
                &state.library_ui.library_list_model,
                format!("{}: {error}", tr("Could not load the local library")),
                true,
            );
        } else {
            set_reference_list_message(
                &state.library_ui.library_list_model,
                tr("Loading local library…"),
                false,
            );
        }
        update_primary_action(state);
        return;
    }
    let term = state.library_ui.library_search.text();
    let library = state.library.borrow();
    let author_filter = selected_reference_filter(&state.library_ui.reference_filters.author);
    let year_filter = selected_reference_filter(&state.library_ui.reference_filters.year);
    let tag_filter = selected_reference_filter(&state.library_ui.reference_filters.tag);
    let kind_filter = selected_reference_filter(&state.library_ui.reference_filters.kind);
    let filters = ReferenceFilterSelection {
        author: author_filter.as_deref(),
        year: year_filter.as_deref(),
        tag: tag_filter.as_deref(),
        kind: kind_filter.as_deref(),
        author_profiles: &library.authors,
    };
    let entries = filtered_reference_entry_refs(
        &library.bibliography.entries,
        &term,
        &filters,
        state.library_ui.reference_sort.selected(),
        state.library_ui.reference_sort_descending.is_active(),
    );
    if entries.is_empty() {
        let message = if library.bibliography.entries.is_empty() {
            tr("Your library starts here: add a reference or import BibTeX.")
        } else {
            tr("No references match the current search and filters.")
        };
        set_reference_list_message(&state.library_ui.library_list_model, message, false);
    } else {
        update_reference_list_entries(&state.library_ui.library_list_model, &entries);
    }
    update_primary_action(state);
}

pub(in crate::app::window) fn set_reference_list_message(
    model: &gio::ListStore,
    text: String,
    retry: bool,
) {
    let message = glib::BoxedAnyObject::new(ReferenceListItem::Message { text, retry });
    model.splice(0, model.n_items(), &[message]);
}

#[cfg(test)]
pub(in crate::app::window) fn replace_reference_list_entries(
    model: &gio::ListStore,
    entries: Vec<BibEntry>,
) {
    let rows = entries
        .into_iter()
        .map(|entry| glib::BoxedAnyObject::new(ReferenceListItem::Entry(entry)))
        .collect::<Vec<_>>();
    model.splice(0, model.n_items(), &rows);
}

fn update_reference_list_entries(model: &gio::ListStore, entries: &[&BibEntry]) {
    let old_len = model.n_items() as usize;
    let matches = |old_index: usize, entry: &BibEntry| {
        model
            .item(old_index as u32)
            .and_then(|item| item.downcast::<glib::BoxedAnyObject>().ok())
            .is_some_and(|item| {
                let row = item.borrow::<ReferenceListItem>();
                matches!(&*row, ReferenceListItem::Entry(existing) if existing == entry)
            })
    };
    let prefix = entries
        .iter()
        .take(old_len)
        .enumerate()
        .take_while(|(index, entry)| matches(*index, entry))
        .count();
    let suffix = entries[prefix..]
        .iter()
        .rev()
        .zip((prefix..old_len).rev())
        .take_while(|(entry, index)| matches(*index, entry))
        .count();
    if prefix == old_len && prefix == entries.len() {
        return;
    }
    let rows = entries[prefix..entries.len() - suffix]
        .iter()
        .map(|entry| glib::BoxedAnyObject::new(ReferenceListItem::Entry((*entry).clone())))
        .collect::<Vec<_>>();
    model.splice(prefix as u32, (old_len - prefix - suffix) as u32, &rows);
}

pub(in crate::app::window) fn refresh_tags(state: &Rc<State>) {
    while let Some(child) = state.library_ui.tags_list.first_child() {
        state.library_ui.tags_list.remove(&child);
    }
    if !state.library_ui.library_ready.get() {
        let message = if let Some(error) = state.library_ui.library_load_error.borrow().as_ref() {
            format!("{}: {error}", tr("Could not load the local library"))
        } else {
            tr("Loading local library…")
        };
        let label = gtk::Label::new(Some(&message));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_margin_top(24);
        label.add_css_class("dim-label");
        state.library_ui.tags_list.append(&label);
        return;
    }

    let tags = state.library.borrow().tags.clone();
    if tags.is_empty() {
        let empty = gtk::Label::new(Some(&tr(
            "No tags yet. Add a tag to organize your references.",
        )));
        empty.set_xalign(0.0);
        empty.set_margin_top(18);
        empty.add_css_class("dim-label");
        state.library_ui.tags_list.append(&empty);
        return;
    }

    let query = state.library_ui.tag_search.text().to_lowercase();
    let mut tags = tags
        .into_iter()
        .filter(|tag| query.is_empty() || tag.to_lowercase().contains(&query))
        .collect::<Vec<_>>();
    tags.sort_by_key(|tag| tag.to_lowercase());
    if state.library_ui.tag_sort_descending.is_active() {
        tags.reverse();
    }
    if tags.is_empty() {
        let empty = gtk::Label::new(Some(&tr("No tags match your search.")));
        empty.set_xalign(0.0);
        empty.set_margin_top(18);
        empty.add_css_class("dim-label");
        state.library_ui.tags_list.append(&empty);
        return;
    }

    for tag in tags {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(3);
        row.set_margin_bottom(3);
        let label = gtk::Label::new(Some(&tag));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        row.append(&label);

        let edit = button("document-edit-symbolic", &tr("Edit tag"));
        let state_for_edit = state.clone();
        let tag_for_edit = tag.clone();
        edit.connect_clicked(move |_| edit_tag(&state_for_edit, Some(tag_for_edit.clone())));
        row.append(&edit);

        let delete = button("user-trash-symbolic", &tr("Remove tag"));
        delete.add_css_class("destructive-action");
        let state_for_delete = state.clone();
        let tag_for_delete = tag.clone();
        delete.connect_clicked(move |_| request_tag_deletion(&state_for_delete, &tag_for_delete));
        row.append(&delete);
        state.library_ui.tags_list.append(&row);
        state
            .library_ui
            .tags_list
            .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    }
}

pub(in crate::app::window) fn setup_author_list_view(state: &Rc<State>) {
    let factory = gtk::SignalListItemFactory::new();
    let state_for_setup = Rc::downgrade(state);
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(3);
        row.set_margin_bottom(3);
        let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
        labels.set_hexpand(true);
        let full_name = gtk::Label::new(None);
        full_name.set_xalign(0.0);
        full_name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        labels.append(&full_name);
        let details = gtk::Label::new(None);
        details.set_xalign(0.0);
        details.set_wrap(true);
        details.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        details.add_css_class("dim-label");
        labels.append(&details);
        let open_details = gtk::Button::new();
        open_details.set_has_frame(false);
        open_details.add_css_class("flat");
        open_details.set_hexpand(true);
        open_details.set_halign(gtk::Align::Fill);
        open_details.set_child(Some(&labels));
        open_details.set_tooltip_text(Some(&tr("Author details")));
        row.append(&open_details);

        let edit = button("document-edit-symbolic", &tr("Edit author"));
        row.append(&edit);
        let delete = button("user-trash-symbolic", &tr("Delete author"));
        delete.add_css_class("destructive-action");
        row.append(&delete);

        let state_for_details = state_for_setup.clone();
        let item_for_details = item.downgrade();
        open_details.connect_clicked(move |_| {
            let (Some(state), Some(item)) =
                (state_for_details.upgrade(), item_for_details.upgrade())
            else {
                return;
            };
            if let Some(AuthorListItem::Author { profile, .. }) = author_list_item(&item) {
                show_author_details(&state, &profile.citation_name);
            }
        });
        let state_for_edit = state_for_setup.clone();
        let item_for_edit = item.downgrade();
        edit.connect_clicked(move |_| {
            let (Some(state), Some(item)) = (state_for_edit.upgrade(), item_for_edit.upgrade())
            else {
                return;
            };
            if let Some(AuthorListItem::Author { profile, .. }) = author_list_item(&item) {
                edit_author(&state, Some(profile.citation_name));
            }
        });
        let state_for_delete = state_for_setup.clone();
        let item_for_delete = item.downgrade();
        delete.connect_clicked(move |_| {
            let (Some(state), Some(item)) = (state_for_delete.upgrade(), item_for_delete.upgrade())
            else {
                return;
            };
            if let Some(AuthorListItem::Author { profile, .. }) = author_list_item(&item) {
                request_author_deletion(&state, &profile.citation_name);
            }
        });

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::None);
        stack.add_named(&row, Some("author"));
        let message = gtk::Label::new(None);
        message.set_xalign(0.0);
        message.set_wrap(true);
        message.set_margin_top(18);
        message.add_css_class("dim-label");
        stack.add_named(&message, Some("message"));
        item.set_child(Some(&stack));
    });
    factory.connect_bind(|_, object| {
        if let Some(item) = object.downcast_ref::<gtk::ListItem>() {
            bind_author_list_item(item);
        }
    });
    state.library_ui.authors_list.set_factory(Some(&factory));
}

fn author_list_item(item: &gtk::ListItem) -> Option<AuthorListItem> {
    let object = item.item()?.downcast::<glib::BoxedAnyObject>().ok()?;
    let item = object.borrow::<AuthorListItem>().clone();
    Some(item)
}

fn bind_author_list_item(item: &gtk::ListItem) {
    let Some(data) = author_list_item(item) else {
        return;
    };
    let Some(stack) = item
        .child()
        .and_then(|child| child.downcast::<gtk::Stack>().ok())
    else {
        return;
    };
    match data {
        AuthorListItem::Message(text) => {
            let Some(message) = stack
                .child_by_name("message")
                .and_then(|child| child.downcast::<gtk::Label>().ok())
            else {
                return;
            };
            message.set_text(&text);
            stack.set_visible_child_name("message");
        }
        AuthorListItem::Author {
            profile,
            reference_count,
        } => {
            let Some(row) = stack
                .child_by_name("author")
                .and_then(|child| child.downcast::<gtk::Box>().ok())
            else {
                return;
            };
            let Some(open_details) = row
                .first_child()
                .and_then(|child| child.downcast::<gtk::Button>().ok())
            else {
                return;
            };
            let Some(labels) = open_details
                .child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
            else {
                return;
            };
            let Some(full_name) = labels
                .first_child()
                .and_then(|child| child.downcast::<gtk::Label>().ok())
            else {
                return;
            };
            let Some(details) = full_name
                .next_sibling()
                .and_then(|child| child.downcast::<gtk::Label>().ok())
            else {
                return;
            };
            full_name.set_text(&profile.full_name);
            let mut detail_parts = vec![ngettext("%d reference", "%d references", reference_count)
                .replace("%d", &reference_count.to_string())];
            if !profile.email.trim().is_empty() {
                detail_parts.push(profile.email.trim().to_owned());
            }
            if !profile.orcid.trim().is_empty() {
                detail_parts.push(format!("{}: {}", tr("ORCID"), profile.orcid.trim()));
            }
            details.set_text(&detail_parts.join(" · "));
            stack.set_visible_child_name("author");
        }
    }
}

fn set_author_list_message(state: &Rc<State>, text: String) {
    let message = glib::BoxedAnyObject::new(AuthorListItem::Message(text));
    state.library_ui.authors_list_model.splice(
        0,
        state.library_ui.authors_list_model.n_items(),
        &[message],
    );
}

pub(in crate::app::window) fn refresh_authors(state: &Rc<State>) {
    if !state.library_ui.library_ready.get() {
        let message = if let Some(error) = state.library_ui.library_load_error.borrow().as_ref() {
            format!("{}: {error}", tr("Could not load the local library"))
        } else {
            tr("Loading local library…")
        };
        set_author_list_message(state, message);
        return;
    }

    let search = state.library_ui.author_search.text().to_lowercase();
    let library = state.library.borrow();
    let mut cached_counts = state.library_ui.author_reference_counts.borrow_mut();
    let reference_counts =
        cached_counts.get_or_insert_with(|| library.reference_counts_by_author());
    let sort_by = state.library_ui.author_sort.selected();
    let descending = state.library_ui.author_sort_descending.is_active();
    let mut authors = library
        .authors
        .iter()
        .filter(|author| {
            search.is_empty()
                || author.full_name.to_lowercase().contains(&search)
                || bibtex::display_bibtex_text(&author.citation_name)
                    .to_lowercase()
                    .contains(&search)
                || author.orcid.to_lowercase().contains(&search)
                || author.email.to_lowercase().contains(&search)
                || author.institution.to_lowercase().contains(&search)
        })
        .map(|author| {
            let name = author.full_name.to_lowercase();
            let primary = if sort_by == 1 {
                author.institution.to_lowercase()
            } else {
                name.clone()
            };
            (primary, name, author.citation_name.to_lowercase(), author)
        })
        .collect::<Vec<_>>();
    authors.sort_by(|left, right| {
        let primary = left.0.cmp(&right.0);
        let primary = if descending {
            primary.reverse()
        } else {
            primary
        };
        primary
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.cmp(&right.2))
    });
    let rows = authors
        .into_iter()
        .map(|(_, _, _, profile)| {
            let reference_count = reference_counts
                .get(&profile.citation_name)
                .copied()
                .unwrap_or(0);
            glib::BoxedAnyObject::new(AuthorListItem::Author {
                profile: profile.clone(),
                reference_count,
            })
        })
        .collect::<Vec<_>>();
    drop(cached_counts);
    drop(library);
    if rows.is_empty() {
        let message = if search.is_empty() {
            tr("No authors yet. Add authors to organize your references.")
        } else {
            tr("No authors match this search.")
        };
        set_author_list_message(state, message);
        return;
    }
    state.library_ui.authors_list_model.splice(
        0,
        state.library_ui.authors_list_model.n_items(),
        &rows,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_list_reuses_unchanged_rows() {
        let model = gio::ListStore::new::<glib::BoxedAnyObject>();
        let first = BibEntry::new("article", "first");
        let second = BibEntry::new("article", "second");
        let third = BibEntry::new("article", "third");
        update_reference_list_entries(&model, &[&first, &second, &third]);
        let first_row = model.item(0).unwrap();
        let third_row = model.item(2).unwrap();

        let mut updated = second.clone();
        updated.set("title", "Updated");
        update_reference_list_entries(&model, &[&first, &updated, &third]);
        assert_eq!(model.item(0).unwrap(), first_row);
        assert_eq!(model.item(2).unwrap(), third_row);
        assert_eq!(model.n_items(), 3);
        let row = model
            .item(1)
            .unwrap()
            .downcast::<glib::BoxedAnyObject>()
            .unwrap();
        assert!(
            matches!(&*row.borrow::<ReferenceListItem>(), ReferenceListItem::Entry(entry) if entry == &updated)
        );

        update_reference_list_entries(&model, &[&first, &third]);
        assert_eq!(model.n_items(), 2);
        assert_eq!(model.item(1).unwrap(), third_row);
    }
}
