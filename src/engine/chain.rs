//! The chain of patterns (API v7): what the UI thread keeps, how a new chain gets to the
//! audio thread, and where the audio thread is in it.
//!
//! The UI thread owns a [`Library`] (every pattern by id, and the rows). On every change it
//! builds an immutable [`Chain`] and hands it over through the [`Exchange`]. The audio thread
//! owns a [`Playhead`]: it picks the new chain up with `try_lock` (it never waits), finds its
//! place in it by row id, and hands the old chain back, so memory is only ever freed on the UI
//! thread.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, AtomicU16, Ordering},
    },
};

use crate::engine::shared::{STEPS, VOICES};

pub const MAX_REPEATS: Repeats = 99;

/// One pattern: a velocity per voice and step (`voice * 16 + step`), and the steps recorded
/// into it since the UI last asked. Steps are atomics, so one step can change while it plays.
pub struct Pattern {
    steps: [AtomicU8; VOICES * STEPS],
    recorded: [AtomicU16; VOICES],
}

impl Pattern {
    pub fn new(velocities: &[u8; VOICES * STEPS]) -> Self {
        Self {
            steps: std::array::from_fn(|i| AtomicU8::new(velocities[i])),
            recorded: std::array::from_fn(|_| AtomicU16::new(0)),
        }
    }

    pub fn set_all(&self, velocities: &[u8; VOICES * STEPS]) {
        for (cell, &v) in self.steps.iter().zip(velocities) {
            cell.store(v, Ordering::Relaxed);
        }
    }

    pub fn set(&self, voice: usize, step: usize, velocity: u8) {
        if voice < VOICES && step < STEPS {
            self.steps[voice * STEPS + step].store(velocity, Ordering::Relaxed);
        }
    }

    pub fn velocity(&self, voice: usize, step: usize) -> u8 {
        self.steps[voice * STEPS + step].load(Ordering::Relaxed)
    }

    pub fn record(&self, voice: usize, step: usize) {
        self.recorded[voice].fetch_or(1 << step, Ordering::Relaxed);
    }

    pub fn take_recorded(&self, voice: usize) -> u16 {
        self.recorded
            .get(voice)
            .map_or(0, |r| r.swap(0, Ordering::Acquire))
    }

    pub fn velocities(&self) -> [u8; VOICES * STEPS] {
        std::array::from_fn(|i| self.steps[i].load(Ordering::Relaxed))
    }

    pub fn snapshot(&self) -> Self {
        Self::new(&self.velocities())
    }
}

/// A row as the audio thread sees it: its pattern is looked up once, when the chain is built.
#[derive(Clone)]
pub struct Row {
    pub id: RowId,
    pub repeats: Repeats,
    /// None: the pattern was never sent; the row plays silence.
    pub steps: Option<Arc<Pattern>>,
}

/// What the audio thread plays. Never changed once built: a change is a new chain.
#[derive(Clone, Default)]
pub struct Chain {
    pub rows: Vec<Row>,
}

impl Chain {
    fn index_of(&self, id: RowId) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }
}

pub type RowId = u32;
pub type PatternId = u32;
pub type Repeats = u8;
/// A step of the bar, 0..16.
pub type Step = u8;
/// A row as the app sends it: its id, the pattern it plays, how many times.
pub type RowSpec = (RowId, PatternId, Repeats);
/// Where the playhead is: the step it plays, in which row, which repeat (from 0).
pub type Position = (Step, RowId, Repeats);

/// The UI thread's side: every pattern by id, and the rows as the app sent them.
#[derive(Default)]
pub struct Library {
    patterns: HashMap<PatternId, Arc<Pattern>>,
    rows: Vec<(RowId, PatternId, Repeats)>,
}

impl Library {
    /// Stores or replaces a pattern. Returns true if the chain must be rebuilt (a new id):
    /// a known one is rewritten in place and is heard at once.
    pub fn set_pattern(&mut self, id: PatternId, velocities: &[u8; VOICES * STEPS]) -> bool {
        match self.patterns.get(&id) {
            Some(p) => {
                p.set_all(velocities);
                false
            }
            None => {
                self.patterns.insert(id, Arc::new(Pattern::new(velocities)));
                true
            }
        }
    }

    pub fn set_step(&self, id: PatternId, voice: usize, step: usize, velocity: u8) {
        if let Some(p) = self.patterns.get(&id) {
            p.set(voice, step, velocity);
        }
    }

    /// Forgets a pattern. The chain playing now keeps its own reference until it is replaced.
    pub fn remove_pattern(&mut self, id: PatternId) {
        self.patterns.remove(&id);
    }

    pub fn set_rows(&mut self, rows: Vec<RowSpec>) {
        self.rows = rows;
    }

    pub fn take_recorded(&self, id: PatternId, voice: usize) -> u16 {
        self.patterns.get(&id).map_or(0, |p| p.take_recorded(voice))
    }

    pub fn build(&self) -> Chain {
        self.chain(Arc::clone)
    }

    pub fn snapshot(&self) -> Chain {
        self.chain(|p| Arc::new(p.snapshot()))
    }

    fn chain(&self, f: impl Fn(&Arc<Pattern>) -> Arc<Pattern>) -> Chain {
        Chain {
            rows: self
                .rows
                .iter()
                .map(|&(id, pattern, repeats)| Row {
                    id,
                    repeats: repeats.clamp(1, MAX_REPEATS),
                    steps: self.patterns.get(&pattern).map(&f),
                })
                .collect(),
        }
    }
}

/// The mailbox between the threads. The UI thread puts a new chain in; the audio thread takes
/// it out and puts back what it no longer needs, which the UI thread then drops.
#[derive(Default)]
pub struct Exchange {
    new: Option<Arc<Chain>>,
    old: Option<Arc<Chain>>,
    retired: Option<Arc<Pattern>>,
}

/// What the audio thread gave back; dropped by the UI thread after it unlocks.
#[must_use = "drop it after the lock is released, not under it"]
pub struct Garbage {
    _chain: Option<Arc<Chain>>,
    _pattern: Option<Arc<Pattern>>,
}

impl Exchange {
    /// UI thread. A chain not picked up yet is simply replaced: only the newest matters.
    pub fn push(&mut self, chain: Arc<Chain>) -> Garbage {
        let unpicked = self.new.replace(chain);
        drop(unpicked); // never seen by the audio thread; dropping it here is fine
        Garbage {
            _chain: self.old.take(),
            _pattern: self.retired.take(),
        }
    }
}

/// Sends [chain] to the audio thread and frees what it gave back, outside the lock.
pub fn publish(exchange: &Mutex<Exchange>, chain: Chain) {
    let chain = Arc::new(chain);
    let garbage = exchange
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(chain);
    drop(garbage);
}

/// The playing row was removed mid-bar: it plays to the end of the bar with the steps it had.
struct Orphan {
    id: RowId,
    steps: Option<Arc<Pattern>>,
    /// The row that followed it in the old order and is still there.
    next: Option<RowId>,
}

/// Where the audio thread is: which row, which repeat, how far into the bar.
pub struct Playhead {
    chain: Arc<Chain>,
    row: usize,
    repeat: Repeats,
    /// Steps of this bar already triggered, 0..=16.
    played: usize,
    orphan: Option<Orphan>,
    /// An orphan's pattern waiting to be handed back to the UI thread.
    retired: Option<Arc<Pattern>>,
}

pub const NO_ROW: RowId = RowId::MAX;

impl Default for Playhead {
    fn default() -> Self {
        Self::new()
    }
}

impl Playhead {
    pub fn new() -> Self {
        Self::with_chain(Arc::new(Chain::default()))
    }

    pub fn with_chain(chain: Arc<Chain>) -> Self {
        Self {
            chain,
            row: 0,
            repeat: 0,
            played: 0,
            orphan: None,
            retired: None,
        }
    }

    pub fn at_chain_end(&self) -> bool {
        if self.played != STEPS {
            return false;
        }

        if self.row + 1 < self.chain.rows.len() {
            return false;
        }

        if self.orphan.is_some() {
            return false;
        }

        self.chain
            .rows
            .get(self.row)
            .is_none_or(|row| self.repeat + 1 >= row.repeats)
    }

    /// Audio thread, once per buffer. Never waits: if the UI thread holds the lock, the new
    /// chain is picked up next buffer. Returns false if the lock was busy.
    pub fn receive(&mut self, exchange: &Mutex<Exchange>, playing: bool) -> bool {
        let Ok(mut x) = exchange.try_lock() else {
            return false;
        };
        if let Some(next) = x.new.take() {
            x.old = Some(self.adopt(next, playing));
        }
        if x.retired.is_none() {
            x.retired = self.retired.take();
        }
        true
    }

    /// Makes [next] the chain and keeps the place in it. Returns the old chain.
    fn adopt(&mut self, next: Arc<Chain>, playing: bool) -> Arc<Chain> {
        let prev = std::mem::replace(&mut self.chain, next);
        if self.orphan.is_some() {
            return prev; // already finishing a removed row's bar
        }
        let Some(playing_row) = prev.rows.get(self.row) else {
            self.row = 0;
            return prev;
        };
        match self.chain.index_of(playing_row.id) {
            // Still there, maybe moved, maybe with another count: the bar and repeats go on.
            Some(i) => self.row = i,
            // Removed mid-bar: finish the bar, then the follower that is still there.
            None if playing && self.played > 0 => {
                let next = prev.rows[self.row + 1..]
                    .iter()
                    .find(|r| self.chain.index_of(r.id).is_some())
                    .map(|r| r.id);
                self.orphan = Some(Orphan {
                    id: playing_row.id,
                    steps: playing_row.steps.clone(),
                    next,
                });
                self.row = 0;
            }
            None => {
                self.row = 0;
                self.repeat = 0;
            }
        }
        prev
    }

    /// Play / play_from: the first repeat of row [row_id], or of the first row.
    pub fn start(&mut self, row_id: RowId) {
        if let Some(o) = self.orphan.take() {
            self.retire(o.steps);
        }
        self.row = self.chain.index_of(row_id).unwrap_or(0);
        self.repeat = 0;
        self.played = 0;
    }

    /// The step to trigger now; moves to the next bar (repeat or row) on the bar line.
    pub fn next_step(&mut self) -> usize {
        if self.played == STEPS {
            self.advance_bar();
        }
        let step = self.played;
        self.played += 1;
        step
    }

    fn advance_bar(&mut self) {
        self.played = 0;
        (self.row, self.repeat) = self.next_row_and_repeat();
        if let Some(o) = self.orphan.take() {
            self.retire(o.steps);
        }
    }

    /// Where the next bar is, as (row, repeat): this row again while it repeats, else the
    /// one after it; after an orphan, its follower.
    fn next_row_and_repeat(&self) -> (usize, Repeats) {
        if let Some(o) = &self.orphan {
            return (
                o.next.and_then(|id| self.chain.index_of(id)).unwrap_or(0),
                0,
            );
        }
        match self.chain.rows.get(self.row) {
            Some(row) if self.repeat + 1 < row.repeats => (self.row, self.repeat + 1),
            Some(_) => ((self.row + 1) % self.chain.rows.len(), 0),
            None => (0, 0),
        }
    }

    fn retire(&mut self, steps: Option<Arc<Pattern>>) {
        match (steps, &self.retired) {
            (Some(p), None) => self.retired = Some(p),
            // Two retired patterns before the UI thread took one: never seen in practice;
            // leaking a few hundred bytes beats freeing memory in the audio callback.
            (Some(p), Some(_)) => std::mem::forget(p),
            (None, _) => {}
        }
    }

    fn steps_at(&self, row: usize) -> Option<&Pattern> {
        self.chain.rows.get(row).and_then(|r| r.steps.as_deref())
    }

    /// What this bar plays.
    pub fn current_bar(&self) -> Option<&Pattern> {
        match &self.orphan {
            Some(o) => o.steps.as_deref(),
            None => self.steps_at(self.row),
        }
    }

    /// What the next bar will play.
    pub fn next_bar(&self) -> Option<&Pattern> {
        self.steps_at(self.next_row_and_repeat().0)
    }

    /// Steps of this bar already triggered (the next step's index, 16 at the bar's end).
    pub fn played(&self) -> usize {
        self.played
    }

    pub fn row_id(&self) -> RowId {
        match &self.orphan {
            Some(o) => o.id,
            None => self.chain.rows.get(self.row).map_or(0, |r| r.id),
        }
    }

    pub fn repeat(&self) -> Repeats {
        self.repeat
    }
}

/// The playhead in one word, so the UI reads step, row and repeat together.
/// Bit 63: playing; bits 16..48: row id; 8..16: repeat; 0..8: step.
pub fn pack_position((step, row_id, repeat): Position) -> u64 {
    1 << 63 | (row_id as u64) << 16 | (repeat as u64) << 8 | step as u64
}

pub fn unpack_position(packed: u64) -> Option<Position> {
    (packed >> 63 == 1).then_some((
        packed as Step,
        (packed >> 16) as RowId,
        (packed >> 8) as Repeats,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(voice: usize, on: &[usize]) -> [u8; VOICES * STEPS] {
        let mut v = [0u8; VOICES * STEPS];
        for &s in on {
            v[voice * STEPS + s] = 100;
        }
        v
    }

    /// Patterns 1 (BD on 0), 2 (SD on 0), 3 (CH on 0).
    fn library() -> Library {
        let mut lib = Library::default();
        lib.set_pattern(1, &steps(0, &[0]));
        lib.set_pattern(2, &steps(1, &[0]));
        lib.set_pattern(3, &steps(6, &[0]));
        lib
    }

    fn send(head: &mut Playhead, ex: &Mutex<Exchange>, lib: &Library, playing: bool) {
        publish(ex, lib.build());
        assert!(head.receive(ex, playing));
    }

    /// Plays [bars] whole bars; returns (row id, repeat) of each.
    fn bars(head: &mut Playhead, bars: usize) -> Vec<(RowId, Repeats)> {
        (0..bars)
            .map(|_| {
                head.next_step();
                let at = (head.row_id(), head.repeat());
                for _ in 1..STEPS {
                    head.next_step();
                }
                at
            })
            .collect()
    }

    #[test]
    fn plays_rows_in_turn_with_repeats_and_wraps() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 2), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(NO_ROW);
        assert_eq!(bars(&mut head, 4), vec![(10, 0), (10, 1), (11, 0), (10, 0)]);
    }

    #[test]
    fn play_from_starts_at_that_row() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 2, 1), (12, 3, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(11);
        assert_eq!(bars(&mut head, 3), vec![(11, 0), (12, 0), (10, 0)]);
    }

    #[test]
    fn a_moved_playing_row_keeps_its_bar_and_repeats() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 3), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(NO_ROW);
        bars(&mut head, 1); // row 10, repeat 0 done
        head.next_step(); // row 10, repeat 1, step 0
        lib.set_rows(vec![(11, 2, 1), (10, 1, 3)]);
        send(&mut head, &ex, &lib, true);
        assert_eq!((head.row_id(), head.repeat(), head.played()), (10, 1, 1));
        for _ in 1..STEPS {
            head.next_step();
        }
        // repeat 2 of row 10, then row 11 (now first), then row 10 again
        assert_eq!(bars(&mut head, 3), vec![(10, 2), (11, 0), (10, 0)]);
    }

    #[test]
    fn fewer_repeats_than_played_moves_on_at_the_bar_line() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 4), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(NO_ROW);
        bars(&mut head, 2);
        head.next_step(); // row 10, repeat 2
        lib.set_rows(vec![(10, 1, 1), (11, 2, 1)]);
        send(&mut head, &ex, &lib, true);
        for _ in 1..STEPS {
            head.next_step();
        }
        assert_eq!(bars(&mut head, 1), vec![(11, 0)]);
    }

    #[test]
    fn a_removed_playing_row_finishes_its_bar_then_its_follower_plays() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 2, 2), (12, 3, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(11);
        head.next_step();
        lib.set_rows(vec![(10, 1, 1), (12, 3, 1)]);
        send(&mut head, &ex, &lib, true);

        // Still row 11, with pattern 2's steps, until the bar ends.
        assert_eq!(head.row_id(), 11);
        assert_eq!(head.current_bar().unwrap().velocity(1, 0), 100);
        for _ in 1..STEPS {
            head.next_step();
        }
        assert_eq!(bars(&mut head, 2), vec![(12, 0), (10, 0)]);
        // Its pattern goes back to the UI thread with the next publish.
        assert!(head.receive(&ex, true));
        assert!(ex.lock().unwrap().retired.is_some());
    }

    #[test]
    fn a_removed_last_row_is_followed_by_the_first() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(11);
        head.next_step();
        lib.set_rows(vec![(10, 1, 1)]);
        send(&mut head, &ex, &lib, true);
        for _ in 1..STEPS {
            head.next_step();
        }
        assert_eq!(bars(&mut head, 1), vec![(10, 0)]);
    }

    #[test]
    fn stopped_only_the_rows_change() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(11);
        head.next_step();
        lib.set_rows(vec![(10, 1, 1)]);
        send(&mut head, &ex, &lib, false);
        assert_eq!(head.row_id(), 10);
    }

    #[test]
    fn a_step_edit_is_heard_at_once_a_new_pattern_needs_a_new_chain() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 4, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(NO_ROW);
        lib.set_step(1, 0, 5, 77);
        assert_eq!(head.current_bar().unwrap().velocity(0, 5), 77);

        assert!(head.next_bar().is_none()); // pattern 4 never sent: silence
        assert!(lib.set_pattern(4, &steps(2, &[3])));
        send(&mut head, &ex, &lib, true);
        assert_eq!(head.next_bar().unwrap().velocity(2, 3), 100);
    }

    #[test]
    fn hits_are_kept_per_pattern() {
        let (ex, mut head, mut lib) = (Mutex::default(), Playhead::new(), library());
        lib.set_rows(vec![(10, 1, 1), (11, 2, 1)]);
        send(&mut head, &ex, &lib, false);
        head.start(NO_ROW);
        head.current_bar().unwrap().record(6, 3);
        head.next_bar().unwrap().record(6, 0);
        assert_eq!(lib.take_recorded(1, 6), 1 << 3);
        assert_eq!(lib.take_recorded(2, 6), 1);
        assert_eq!(lib.take_recorded(1, 6), 0);
    }

    #[test]
    fn the_busy_lock_is_not_waited_for() {
        let (ex, mut head) = (Mutex::<Exchange>::default(), Playhead::new());
        let held = ex.lock().unwrap();
        assert!(!head.receive(&ex, true));
        drop(held);
    }

    #[test]
    fn position_round_trips() {
        assert_eq!(
            unpack_position(pack_position((15, 1_000_007, 98))),
            Some((15, 1_000_007, 98))
        );
        assert_eq!(unpack_position(0), None);
    }
}
