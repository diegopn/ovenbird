use super::*;

pub(in crate::app::window) fn reference_filter_values(
    entries: &[BibEntry],
) -> ReferenceFilterOptions {
    let authors = sorted_reference_values(entries.iter().flat_map(reference_authors));
    let years = sorted_reference_values(entries.iter().filter_map(reference_year));
    let tags = sorted_reference_values(entries.iter().flat_map(reference_tags));
    let kinds = sorted_reference_values(
        entries
            .iter()
            .map(|entry| bibtex::reference_type_label(&entry.entry_type)),
    );
    ReferenceFilterOptions {
        authors,
        years,
        tags,
        kinds,
    }
}

pub(in crate::app::window) fn reference_filter_author_names(
    citation_names: &[String],
    profiles: &[AuthorProfile],
) -> Vec<String> {
    let mut profile_names = HashMap::new();
    for profile in profiles {
        profile_names
            .entry(author_selection_identity(&profile.citation_name))
            .or_insert_with(|| bibtex::display_bibtex_text(&profile.full_name));
    }

    let mut seen = HashSet::new();
    let names = citation_names.iter().filter_map(|citation_name| {
        let identity = author_selection_identity(citation_name);
        if !seen.insert(identity.clone()) {
            return None;
        }
        Some(
            profile_names
                .get(&identity)
                .filter(|full_name: &&String| !full_name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| bibtex::display_bibtex_text(citation_name)),
        )
    });
    sorted_reference_values(names)
}

pub(in crate::app::window) fn sorted_reference_values(
    values: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let mut values = values
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    values.sort_by_cached_key(|value| value.to_lowercase());
    values
}

pub(in crate::app::window) fn reference_authors(entry: &BibEntry) -> Vec<String> {
    let author = if entry.get("author").trim().is_empty() {
        entry.get("editor")
    } else {
        entry.get("author")
    };
    bibtex::display_bibtex_names(author)
}

pub(in crate::app::window) fn reference_year(entry: &BibEntry) -> Option<String> {
    let year = entry.get("year").trim();
    if !year.is_empty() {
        return Some(year.to_owned());
    }
    let date = entry.get("date").trim();
    let year = date.chars().take(4).collect::<String>();
    (year.len() == 4 && year.chars().all(|character| character.is_ascii_digit())).then_some(year)
}

pub(in crate::app::window) fn reference_tags(entry: &BibEntry) -> Vec<String> {
    ["keywords", "tags"]
        .into_iter()
        .flat_map(|field| entry.get(field).split([',', ';']))
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
pub(in crate::app::window) fn reference_matches_filters(
    entry: &BibEntry,
    author: Option<&str>,
    year: Option<&str>,
    tag: Option<&str>,
) -> bool {
    let filters = ReferenceFilterSelection {
        author,
        year,
        tag,
        kind: None,
        author_profiles: &[],
    };
    reference_matches_filters_with_type(entry, &filters)
}

#[cfg(test)]
pub(in crate::app::window) fn reference_matches_filters_with_type(
    entry: &BibEntry,
    filters: &ReferenceFilterSelection<'_>,
) -> bool {
    matches_reference_filters(entry, filters, &matching_author_identities(filters))
}

fn matching_author_identities(filters: &ReferenceFilterSelection<'_>) -> Option<HashSet<String>> {
    let selected = author_selection_identity(filters.author?);
    let mut identities = HashSet::from([selected.clone()]);
    identities.extend(
        filters
            .author_profiles
            .iter()
            .filter(|profile| author_selection_identity(&profile.full_name) == selected)
            .map(|profile| author_selection_identity(&profile.citation_name)),
    );
    Some(identities)
}

fn matches_reference_filters(
    entry: &BibEntry,
    filters: &ReferenceFilterSelection<'_>,
    authors: &Option<HashSet<String>>,
) -> bool {
    let year_matches = filters.year.is_none_or(|selected| {
        reference_year(entry).is_some_and(|candidate| candidate.eq_ignore_ascii_case(selected))
    });
    let kind_matches = filters.kind.is_none_or(|selected| {
        bibtex::reference_type_label(&entry.entry_type).eq_ignore_ascii_case(selected)
    });
    let tag_matches = filters.tag.is_none_or(|selected| {
        ["keywords", "tags"].into_iter().any(|field| {
            entry
                .get(field)
                .split([',', ';'])
                .map(str::trim)
                .any(|tag| !tag.is_empty() && tag.eq_ignore_ascii_case(selected))
        })
    });
    year_matches
        && kind_matches
        && tag_matches
        && authors.as_ref().is_none_or(|identities| {
            reference_authors(entry)
                .iter()
                .any(|candidate| identities.contains(&author_selection_identity(candidate)))
        })
}

#[cfg(test)]
pub(in crate::app::window) fn filtered_reference_entries(
    entries: &[BibEntry],
    search: &str,
    filters: &ReferenceFilterSelection<'_>,
    sort_by: u32,
    descending: bool,
) -> Vec<BibEntry> {
    filtered_reference_entry_refs(entries, search, filters, sort_by, descending)
        .into_iter()
        .cloned()
        .collect()
}

pub(in crate::app::window) fn filtered_reference_entry_refs<'a>(
    entries: &'a [BibEntry],
    search: &str,
    filters: &ReferenceFilterSelection<'_>,
    sort_by: u32,
    descending: bool,
) -> Vec<&'a BibEntry> {
    let search = search.trim().to_lowercase();
    let authors = matching_author_identities(filters);
    let mut entries = entries
        .iter()
        .filter(|entry| matches_reference_filters(entry, filters, &authors))
        .filter(|entry| bibtex::entry_matches_search_normalized(entry, &search))
        .collect::<Vec<_>>();
    sort_reference_entries(&mut entries, sort_by, descending);
    entries
}

pub(in crate::app::window) fn sort_reference_entries<T: std::borrow::Borrow<BibEntry>>(
    entries: &mut [T],
    sort_by: u32,
    descending: bool,
) {
    entries.sort_by_cached_key(|entry| {
        let entry = entry.borrow();
        let primary = match sort_by {
            1 => ReferenceSortPrimary::Text(reference_authors(entry).join(" ").to_lowercase()),
            2 => ReferenceSortPrimary::Year(
                reference_year(entry).and_then(|year| year.parse::<u32>().ok()),
            ),
            3 => ReferenceSortPrimary::Tags(reference_tag_sort_key(entry)),
            _ => ReferenceSortPrimary::Text(reference_title(entry).to_lowercase()),
        };
        ReferenceSortKey {
            primary,
            tie_title: (sort_by != 0).then(|| reference_title(entry).to_lowercase()),
            key: entry.key.to_lowercase(),
            descending,
        }
    });
}

#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum ReferenceSortPrimary {
    Text(String),
    Year(Option<u32>),
    Tags(Vec<String>),
}

#[derive(Eq, PartialEq)]
struct ReferenceSortKey {
    primary: ReferenceSortPrimary,
    tie_title: Option<String>,
    key: String,
    descending: bool,
}

impl Ord for ReferenceSortKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        if self.descending != other.descending {
            return self.descending.cmp(&other.descending);
        }
        let primary = self.primary.cmp(&other.primary);
        let primary = if self.descending {
            primary.reverse()
        } else {
            primary
        };
        primary
            .then_with(|| self.tie_title.cmp(&other.tie_title))
            .then_with(|| self.key.cmp(&other.key))
    }
}

impl PartialOrd for ReferenceSortKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub(in crate::app::window) fn reference_tag_sort_key(entry: &BibEntry) -> Vec<String> {
    let mut tags = reference_tags(entry)
        .into_iter()
        .map(|tag| tag.to_lowercase())
        .collect::<Vec<_>>();
    tags.sort();
    tags.dedup();
    tags
}

pub(in crate::app::window) fn reference_title(entry: &BibEntry) -> String {
    if entry.get("title").trim().is_empty() {
        bibtex::display_bibtex_text(&entry.key)
    } else {
        bibtex::display_bibtex_text(entry.get("title"))
    }
}

pub(in crate::app::window) fn selected_reference_filter(
    dropdown: &gtk::DropDown,
) -> Option<String> {
    if dropdown.selected() == 0 || dropdown.selected() == gtk::INVALID_LIST_POSITION {
        return None;
    }
    dropdown
        .selected_item()?
        .downcast::<gtk::StringObject>()
        .ok()
        .map(|item| item.string().to_string())
}

pub(in crate::app::window) fn set_reference_filter_options(
    dropdown: &gtk::DropDown,
    all_label: &str,
    values: Vec<String>,
) {
    let mut options = vec![all_label.to_owned()];
    options.extend(values);

    let options_unchanged = dropdown
        .model()
        .and_then(|model| model.downcast::<gtk::StringList>().ok())
        .is_some_and(|model| {
            model.n_items() as usize == options.len()
                && options.iter().enumerate().all(|(index, option)| {
                    model
                        .string(index as u32)
                        .is_some_and(|current| current.as_str() == option)
                })
        });
    if options_unchanged {
        return;
    }

    let selection = selected_reference_filter(dropdown);
    let model_strings = options.iter().map(String::as_str).collect::<Vec<_>>();
    let model = gtk::StringList::new(&model_strings);
    dropdown.set_model(Some(&model));
    let selected = selection
        .and_then(|value| options.iter().position(|option| option == &value))
        .unwrap_or(0);
    dropdown.set_selected(selected as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_filter_matches_profile_full_name_and_citation_name() {
        let mut matching = BibEntry::new("article", "match");
        matching.set("author", "Doe, Jane and Smith, Alex");
        let mut other = BibEntry::new("article", "other");
        other.set("author", "Doe, John");
        let profiles = [AuthorProfile::from_full_name("Jane Doe")];
        for selected in ["Jane Doe", "Doe, Jane"] {
            let filters = ReferenceFilterSelection {
                author: Some(selected),
                year: None,
                tag: None,
                kind: None,
                author_profiles: &profiles,
            };
            let entries = [matching.clone(), other.clone()];
            let found = filtered_reference_entry_refs(&entries, "", &filters, 0, false);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].key, "match");
        }
    }
}
