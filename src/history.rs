use std::time::{Duration, Instant};

const MAX_HISTORY_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MIN_HISTORY_STATES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorState {
    pub source: String,
    pub source_cursor: usize,
    pub visual_cursor: usize,
    pub mode: EditorMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Code,
    Visual,
}

#[derive(Debug, Clone)]
struct Snapshot {
    state: EditorState,
    group: Option<String>,
    at: Instant,
}

#[derive(Debug, Clone)]
pub struct EditorHistory {
    snapshots: Vec<Snapshot>,
    cursor: usize,
    capacity: usize,
    source_bytes: usize,
    coalesce_window: Duration,
}

impl EditorHistory {
    pub fn new(initial: EditorState) -> Self {
        let source_bytes = initial.source.len();
        Self {
            snapshots: vec![Snapshot {
                state: initial,
                group: None,
                at: Instant::now(),
            }],
            cursor: 0,
            capacity: 200,
            source_bytes,
            coalesce_window: Duration::from_millis(700),
        }
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.snapshots.len()
    }

    pub fn record(&mut self, state: EditorState, group: Option<&str>, now: Instant) {
        if self.snapshots[self.cursor].state == state {
            return;
        }
        let discarded_bytes = self.snapshots[self.cursor + 1..]
            .iter()
            .map(|snapshot| snapshot.state.source.len())
            .sum::<usize>();
        self.source_bytes = self.source_bytes.saturating_sub(discarded_bytes);
        self.snapshots.truncate(self.cursor + 1);
        let previous = &self.snapshots[self.cursor];
        let coalesce = group.is_some()
            && previous.group.as_deref() == group
            && now.saturating_duration_since(previous.at) <= self.coalesce_window;
        if coalesce {
            let previous_bytes = self.snapshots[self.cursor].state.source.len();
            self.source_bytes = self
                .source_bytes
                .saturating_sub(previous_bytes)
                .saturating_add(state.source.len());
            self.snapshots[self.cursor] = Snapshot {
                state,
                group: group.map(str::to_owned),
                at: now,
            };
            self.trim_to_limits();
            return;
        }
        self.source_bytes = self.source_bytes.saturating_add(state.source.len());
        self.snapshots.push(Snapshot {
            state,
            group: group.map(str::to_owned),
            at: now,
        });
        self.cursor = self.snapshots.len() - 1;
        self.trim_to_limits();
    }

    fn trim_to_limits(&mut self) {
        while self.snapshots.len() > MIN_HISTORY_STATES
            && (self.snapshots.len() > self.capacity
                || self.source_bytes > MAX_HISTORY_SOURCE_BYTES)
        {
            let removed = self.snapshots.remove(0);
            self.source_bytes = self.source_bytes.saturating_sub(removed.state.source.len());
            self.cursor -= 1;
        }
    }

    pub fn undo(&mut self) -> Option<&EditorState> {
        if !self.can_undo() {
            return None;
        }
        self.cursor -= 1;
        Some(&self.snapshots[self.cursor].state)
    }

    pub fn redo(&mut self) -> Option<&EditorState> {
        if !self.can_redo() {
            return None;
        }
        self.cursor += 1;
        Some(&self.snapshots[self.cursor].state)
    }
}

#[cfg(test)]
mod tests {
    use super::{EditorHistory, EditorMode, EditorState};
    use std::time::{Duration, Instant};

    #[test]
    fn large_documents_keep_recent_undo_states_within_memory_budget() {
        const SNAPSHOT_BYTES: usize = 8 * 1024 * 1024;

        let start = Instant::now();
        let mut initial_source = vec![b'x'; SNAPSHOT_BYTES];
        initial_source[0] = b'a';
        let mut history = EditorHistory::new(EditorState {
            source: String::from_utf8(initial_source).unwrap(),
            source_cursor: 0,
            visual_cursor: 0,
            mode: EditorMode::Code,
        });

        for marker in b'b'..=b'j' {
            let mut source = vec![b'x'; SNAPSHOT_BYTES];
            source[0] = marker;
            history.record(
                EditorState {
                    source: String::from_utf8(source).unwrap(),
                    source_cursor: 0,
                    visual_cursor: 0,
                    mode: EditorMode::Code,
                },
                None,
                start + Duration::from_secs(u64::from(marker - b'a')),
            );
        }

        let mut reachable_states = Vec::new();
        while let Some(state) = history.undo() {
            reachable_states.push(state.source.as_bytes()[0]);
        }

        assert_eq!(reachable_states.len(), 7);
        assert_eq!(reachable_states.last(), Some(&b'c'));
    }

    #[test]
    fn coalesced_edits_trim_older_states_when_the_document_grows() {
        const SMALL_SNAPSHOT_BYTES: usize = 8 * 1024 * 1024;
        const LARGE_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;

        let start = Instant::now();
        let mut history = EditorHistory::new(state(b'a', SMALL_SNAPSHOT_BYTES));
        history.record(
            state(b'b', SMALL_SNAPSHOT_BYTES),
            Some("checkpoint"),
            start + Duration::from_millis(100),
        );
        history.record(
            state(b'c', SMALL_SNAPSHOT_BYTES),
            Some("typing"),
            start + Duration::from_millis(200),
        );
        history.record(
            state(b'd', LARGE_SNAPSHOT_BYTES),
            Some("typing"),
            start + Duration::from_millis(300),
        );

        let mut reachable_states = Vec::new();
        while let Some(state) = history.undo() {
            reachable_states.push(state.source.as_bytes()[0]);
        }

        assert_eq!(reachable_states, [b'b']);
    }

    fn state(marker: u8, source_bytes: usize) -> EditorState {
        let mut source = vec![b'x'; source_bytes];
        source[0] = marker;
        EditorState {
            source: String::from_utf8(source).unwrap(),
            source_cursor: 0,
            visual_cursor: 0,
            mode: EditorMode::Code,
        }
    }
}
