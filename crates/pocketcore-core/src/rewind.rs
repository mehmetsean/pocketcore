//! Rewind ring buffer.
use crate::snapshot::{restore, snapshot};
use crate::{Cpu, SysBus};
use std::collections::VecDeque;

/// Keeps the newest snapshots, one per N frames. Memory is capacity times snapshot size.
pub struct RewindBuffer {
    every: u32,
    capacity: usize,
    count: u32,
    snaps: VecDeque<Vec<u8>>,
}

impl RewindBuffer {
    /// One snapshot every `every` frames, at most `capacity` kept. Zero is raised to one.
    pub fn new(every: u32, capacity: usize) -> RewindBuffer {
        RewindBuffer {
            every: every.max(1),
            capacity: capacity.max(1),
            count: 0,
            snaps: VecDeque::new(),
        }
    }

    /// Snapshots held.
    pub fn len(&self) -> usize {
        self.snaps.len()
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.snaps.is_empty()
    }

    /// Bytes held.
    pub fn bytes(&self) -> usize {
        self.snaps.iter().map(|s| s.len()).sum()
    }

    /// Add a snapshot as the newest. The oldest is dropped when full.
    pub fn push(&mut self, snap: Vec<u8>) {
        if self.snaps.len() == self.capacity {
            self.snaps.pop_front();
        }
        self.snaps.push_back(snap);
    }

    /// Remove the `steps` newest and return the last one removed. Nothing changes for 0 or too many.
    pub fn pop_back(&mut self, steps: usize) -> Option<Vec<u8>> {
        if steps == 0 || steps > self.snaps.len() {
            return None;
        }
        let keep = self.snaps.len() - steps;
        let out = self.snaps.remove(keep);
        self.snaps.truncate(keep);
        out
    }

    /// Call once after each frame. Takes a snapshot on every Nth call.
    pub fn on_frame(&mut self, cpu: &Cpu, bus: &SysBus) {
        self.count += 1;
        if self.count >= self.every {
            self.count = 0;
            self.push(snapshot(cpu, bus));
        }
    }

    /// Go back `steps` snapshots. False when there are not that many.
    pub fn rewind(
        &mut self,
        cpu: &mut Cpu,
        bus: &mut SysBus,
        steps: usize,
    ) -> Result<bool, crate::SnapshotError> {
        match self.pop_back(steps) {
            Some(bytes) => restore(cpu, bus, &bytes).map(|()| true),
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests;
