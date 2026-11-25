//! Rewind buffer.
use crate::snapshot::{restore, snapshot};
use crate::{Cpu, SysBus};
use std::collections::VecDeque;

/// Rewind buffer.
pub struct RewindBuffer {
    every: u32,
    capacity: usize,
    count: u32,
    snaps: VecDeque<Vec<u8>>,
}

impl RewindBuffer {
    /// Costs memory.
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

    /// Is empty.
    pub fn is_empty(&self) -> bool {
        self.snaps.is_empty()
    }

    /// Bytes held.
    pub fn bytes(&self) -> usize {
        self.snaps.iter().map(|s| s.len()).sum()
    }

    /// Add newest.
    pub fn push(&mut self, snap: Vec<u8>) {
        if self.snaps.len() == self.capacity {
            self.snaps.pop_front();
        }
        self.snaps.push_back(snap);
    }

    /// Remove newest.
    pub fn pop_back(&mut self, steps: usize) -> Option<Vec<u8>> {
        if steps == 0 || steps > self.snaps.len() {
            return None;
        }
        let keep = self.snaps.len() - steps;
        let out = self.snaps.remove(keep);
        self.snaps.truncate(keep);
        out
    }

    /// Per frame.
    pub fn on_frame(&mut self, cpu: &Cpu, bus: &SysBus) {
        self.count += 1;
        if self.count >= self.every {
            self.count = 0;
            self.push(snapshot(cpu, bus));
        }
    }

    /// Go back.
    pub fn rewind(
        &mut self,
        cpu: &mut Cpu,
        bus: &mut SysBus,
        steps: usize,
    ) -> Result<bool, crate::SnapshotError> {
        if steps == 0 || steps > self.snaps.len() {
            return Ok(false);
        }
        let keep = self.snaps.len() - steps;
        restore(cpu, bus, &self.snaps[keep])?;
        self.snaps.truncate(keep);
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
