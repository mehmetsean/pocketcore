# ADR 15: APU driven by the bus, sampled by an accumulator

Status: accepted

## Context
Item 4 in docs/spec.md needs four sound channels, a frame sequencer and a sample buffer, with no audio device in the core (ADR 1). ADR 2 ticks every unit at each bus access, so the APU sees the same M-cycle clock as the timer and PPU.

## Options
- Frame sequencer clock: (a) a private 8192 T-cycle counter in the APU; (b) the falling edge of timer counter bit 12 (DIV bit 4), the way Pan Docs describes it (https://gbdev.io/pandocs/Audio_details.html). Option (a) ignores a write to DIV. Option (b) steps the sequencer when a DIV write clears a high bit, and needs one accessor on the timer.
- Channel clocking: (a) step each channel by the cycles elapsed since the last event; (b) step each channel once per T-cycle. Option (a) computes the next event time for each channel. Option (b) is one update per channel per T-cycle, which keeps the code simple and is the chosen design.
- Sample generation: (a) a resampling filter; (b) one accumulator: add the sample rate at every T-cycle and emit a frame when the sum reaches 4,194,304. Option (b) gives exactly `rate` frames per 4,194,304 T-cycles, needs no floating point and is deterministic. It does no low-pass filtering, so high notes can alias.
- Buffer: (a) a ring buffer that overwrites the oldest data; (b) a `Vec<i16>` that the frontend drains. A frontend that never drains must not grow the buffer without bound.
- Registers: (a) decode every register into channel fields and rebuild it on read; (b) keep the raw byte for reads and decode on write.

## Decision
- The APU is a struct in `crates/pocketcore-core/src/apu.rs` with one module per channel kind (`square.rs`, `wave.rs`, `noise.rs`) and shared length and envelope units in `parts.rs`. The channel one sweep lives in the square module with a flag, so channel two reuses the same code.
- `SysBus::tick` calls `Apu::tick(timer.div_bit())` after the timer. A write to DIV calls `Apu::watch_div` with the new bit. Both go through the same edge check: the step runs when the bit goes from 1 to 0 and the APU is on. Step 0 clocks length, step 2 and 6 clock length and sweep, step 7 clocks the envelopes. Power on sets the next step to 0.
- Channels step once per T-cycle (four per M-cycle) while the APU is on. Square period is (2048 - frequency) x 4 T-cycles, wave period is (2048 - frequency) x 2, noise period is the divisor table value shifted left by the clock shift, and shifts 14 and 15 never clock the LFSR.
- Registers FF10 to FF25 are stored as written and read with the per-register OR mask from Pan Docs. They are decoded into channel fields at write time. NR52 is built from the power flag and the channel on flags. Power off zeroes every register, resets all channels, stops the sequencer and keeps wave RAM. Writes to FF10 to FF25 are ignored while off.
- A channel starts on trigger only if its DAC is on (envelope initial volume or direction bits for channels 1, 2 and 4, NR30 bit 7 for channel 3). Clearing the DAC bits turns the channel off.
- Output is off until `set_sample_rate` is called with 0 or a rate from 8,000 to 192,000 Hz; other values return `RateError`. Each frame is two `i16` values, left then right, taken from the four channel levels (0 to 15) routed by NR51 and scaled by NR50 (volume plus one) and a constant 64. The range is 0 to 30,720. The signal is not centered and has no high-pass filter.
- `drain_samples` takes the whole `Vec`. The buffer holds at most 65,536 frames. Further frames are dropped and counted, and `dropped_frames` reports the count, so the loss is visible instead of silent.

## Consequences
The same writes and the same tick sequence give the same samples, because nothing reads a clock or a random source. Property tests in `crates/pocketcore-core/src/apu/tests.rs` check that running the same writes twice gives identical output and the hand-derived frame count, the sample range and the unreadable bits. They do not check the sample values; unit tests do that. Unit tests hold values derived by hand from the Pan Docs rules: duty tables, length expiry steps, envelope steps, sweep overflow, the 7 bit LFSR sequence and the NR52 byte. Bus tests check the DIV edge timing.

Model choice, not a hardware fact: the APU tracks the DIV bit while it is off, so powering on while the bit is high steps at the next falling edge, starting at step 0. A DIV write that clears a high bit steps the sequencer once, and the next step comes a full 8,192 T-cycles later. A DIV write while the APU is off does not step.

Not modeled: the extra length clock when the length enable bit is set between steps, the sweep rule that clears negate after use, the wave channel start delay and its RAM access limits while playing (RAM is read and written directly), length counter writes while off, length counters surviving power off, the envelope write glitches, and the NR50 VIN bits. Audio accuracy is therefore approximate, and no public sound test ROM has been run. Channel stepping cost is not benchmarked. Filtering and centering the signal are left to the frontend.
