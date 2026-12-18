---
tags: [code, apu, audio]
updated: 2026-12-18
---

# apu module

Part of [[Home]]; see [[gb-core overview]]. Files under `crates/gb-core/src/apu/`: `mod.rs` (322 lines),
`square.rs` (291), `wave.rs` (252), `noise.rs` (174), `envelope.rs` (113), `length.rs` (91), `mixer.rs` (103).
Hardware: [[APU]]. Output API: [[audio module]]. Decision: [[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]].

## Responsibility

Model the four sound channels, the frame sequencer state, the registers 0xFF10-0xFF3F and the mixer, and produce
stereo samples at the host rate. The module imports only `audio` (for the rate limits); `bus` wires it to the
timer's frame-sequencer events.

## mod.rs

`Apu { ch1, ch2: SquareChannel, ch3: WaveChannel, ch4: NoiseChannel, mixer, nr50, nr51, quirks: SoundQuirks, powered, frame_seq_step,
frame_sequencer_lag, deferred_frame_step, last_t_cycle, buffer (512 stereo frames), buffer_len }`. Methods:

- `new(sample_rate, quirks)`: DMG post-boot state (NR50 0x77, NR51 0xF3, powered, channel 1 enabled at volume 0) for both models; `quirks` selects the model differences.
- `advance_to(now)`: catch-up: for each T-cycle from `last_t_cycle` to `now` it ticks the four channels (only
  while powered), asks each for its output and pushes the frame into the mixer; a produced sample goes into the
  buffer (dropped when the 512-frame buffer is full).
- `step_frame_sequencer(now)`: first `advance_to(now)`, then, when powered, clocks length (steps 0, 2, 4, 6), the
  sweep (2, 6) or the envelopes (7) and advances `frame_seq_step` modulo 8.
- `clock_frame_sequencer(now, double_speed)`: the call for a timer edge. In double speed with `frame_sequencer_lag` set it only marks `deferred_frame_step`; otherwise it steps at once. `release_deferred_frame_step(now)` runs the marked step and the bus calls it at the start of the next M-cycle, so the step is one double-speed M-cycle late. `toggle_frame_sequencer_lag()` is called at every switch into double speed; power on clears the lag and the mark ([[CGB speed switch]], AGE `spsw-ch2-lc-delay`).
- `read(address, now)` and `write(address, value, now)`: advance to `now` first; reads OR in the per-register
  unused-bit masks; writes while powered off reach only wave RAM, NR52 and the NRx1 length registers (only wave RAM and NR52 when `quirks.length_follows_power`). `peek` also answers PCM12 and PCM34 (FF76, FF77) with `pcm_byte(low, high)` from the channels' `output()`; the bus routes them only on the Cgb model.
- `take_samples()`: returns and clears the buffered frames.
- NR52 write: power off clears NR50, NR51 and every channel's registers (`power_off(clear_length)` keeps wave RAM and, unless `quirks.length_follows_power`, the length counters); power on resets `frame_seq_step` to 0. `read_nr52` builds bit 7 and the channel flags.

## Catch-up model

The APU is not ticked per M-cycle. `advance_to(now)` is called on APU register access, before each
frame-sequencer step, after every CPU step inside `run_frame` and `skip_frame` (`bus.advance_apu`), and at the
end of a frame ([[machine module]], [[bus module]]). The timer reports the DIV bit-12 falling edge as
`TimerEvents.div_apu` and the bus calls `clock_frame_sequencer(now, double_speed)` (after `release_deferred_frame_step` at the start of the M-cycle), which steps at once or defers by one M-cycle; a DIV write that
causes the edge does the same, and the two counter clears of a speed switch call `step_frame_sequencer` directly ([[timer module]]).

## Debug read (M9)

`Apu::peek(address)` returns a register without catching the APU up, so the debugger sees the state of the last
catch-up and the read changes nothing. The bus `read` still catches up first ([[bus module]]).

## Submodules

- `envelope.rs`: `Envelope` shared by channels 1, 2 and 4: `from_register`, `read`, `write(value,
  channel_enabled)` (zombie-mode behaviour), `trigger(frame_seq_step)` (extra tick before step 7), `clock`,
  `volume`, `dac_enabled`.
- `length.rs`: `LengthCounter` shared by all four: `new(max)`, `new_dmg(max)`, `power_off(clear)`, `load`, `clock`,
  `write_control`, `write_enable(enabled, step)` (the extra length clock), `trigger(step)` (zero-length reload);
  `ControlWrite` enum.
- `square.rs`: `SquareChannel` (`new_dmg_ch1` with sweep, `new_dmg_ch2`): duty table, frequency timer
  `(2048 - f) * 4`, `clock_sweep`, `apply_sweep`, `calc_sweep_freq` (negate and overflow rules), `trigger` keeping
  the low two timer bits; post-boot channel 1 frequency 0x7C1, channel 2 0x7FF.
- `wave.rs`: `WaveChannel`: 16-byte wave RAM, 32 samples, timer period `(2048 - f) * 2`, a 6 T-cycle trigger
  delay, a short CPU access window (`cpu_wave_ram_index`), `corrupt_wave_ram` on a trigger while playing; both are skipped when the channel is built with `access_window` false (Cgb model), where the CPU always reaches the byte being played.
- `noise.rs`: `NoiseChannel`: 15-bit LFSR initialised to 0x7FFF, optional width mode (bit 6 feedback), divisor
  table, clock shifts above 13 stop the register, envelope and length.
- `mixer.rs`: `Mixer::new(sample_rate)` (clamps to 8,000-192,000 Hz) and `push_t_cycle(channels, nr50, nr51) ->
  Option<[i16; 2]>`: DAC model (`DAC_CENTER - 2 * level`, off contributes 0), NR51 panning, NR50 volume
  (volume + 1 per side), a fractional phase accumulator (`phase += sample_rate` against 4,194,304) that averages
  the accumulated sum into one frame, a sample scale of 32, and an i64 fixed-point high-pass capacitor with 16
  fractional bits whose coefficient is `6,176,000 / sample_rate` (cutoff about 15 Hz).

## Tests

No unit tests of its own. blargg `dmg_sound` 01-12 on the Dmg model and `cgb_sound` 01-12 on `Model::Cgb` (registers, length counter, trigger, sweep, sweep details,
overflow on trigger, length/sweep period sync, length during power, wave read/trigger/write while on, registers
after power) pass through a cartridge-RAM runner; `tests/audio.rs` covers silence, samples per frame and DAC
decay ([[Test suites]], [[Test results]]).

## Known gaps

- Sub-sample duty phase after power-on is not modelled (rejected in review).
- CGB differences beyond those blargg `cgb_sound` checks (see [[APU]]); the Cgb model starts with the DMG post-boot state and zeroed wave RAM.
- The 512-frame buffer drops samples if a host does not drain it; `run_frame` drains it after every CPU step.
