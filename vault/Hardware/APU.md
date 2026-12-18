---
tags: [hardware, apu, audio]
updated: 2026-12-18
---

# APU

Part of [[Home]]. Reference for the Game Boy sound hardware as the core models it (milestone M6). Code:
[[apu module]] (`apu/`), output API [[audio module]], desktop consumer [[gb-desktop audio module]]. Decision:
[[ADR-0010 APU catch-up model and audio-governed wall-clock pacing]]. Verified by blargg `dmg_sound` 01-12
and, on the Cgb model, `cgb_sound` 01-12 ([[Test results]]).

## Registers (0xFF10-0xFF3F)

| Registers | Channel or role |
| --- | --- |
| NR10-NR14 (0xFF10-0xFF14) | channel 1: square with sweep |
| NR21-NR24 (0xFF16-0xFF19) | channel 2: square |
| NR30-NR34 (0xFF1A-0xFF1E) | channel 3: wave |
| NR41-NR44 (0xFF20-0xFF23) | channel 4: noise |
| NR50 (0xFF24) | master volume, left and right |
| NR51 (0xFF25) | channel panning |
| NR52 (0xFF26) | power bit 7 and channel-on flags (read-only bits 0-3) |
| 0xFF30-0xFF3F | wave RAM, 16 bytes |

Unreadable bits read as 1 through per-register masks (for example NR10 reads `| 0x80`, NR52 `| 0x70`).
Unmapped addresses in the range return 0xFF.

## Frame sequencer

A 512 Hz sequencer with 8 steps (`frame_seq_step` holds the next step). It is driven by the falling edge of bit
12 of the timer's internal counter, i.e. the DIV bit that falls every 8192 T-cycles, and also by a DIV write that
causes such a falling edge ([[Timer]]). Steps: length is clocked on steps 0, 2, 4, 6; the sweep on steps 2 and
6; the envelopes on step 7. It runs only while NR52 power is on; powering on resets the next step to 0.

## Channels

- **Square 1 and 2**: duty (four 8-step patterns), length counter (64), envelope; channel 1 also has a sweep
  (period, negate, shift). The frequency timer period is `(2048 - frequency) * 4` T-cycles.
- **Wave**: 32 four-bit samples from wave RAM, volume code (mute, 100, 50, 25 percent), length counter (256), DAC
  enable bit in NR30.
- **Noise**: 15-bit LFSR with optional 7-bit width mode, divisor table (8, 16, 32, 48, 64, 80, 96, 112) shifted by
  the clock shift, length counter (64), envelope. Clock shifts 14 and 15 stop the LFSR.
- Channels are clocked only while NR52 power is on; pulse timers only while the channel is enabled.

## DMG post-boot state

NR52 = 0xF1 (powered, channel 1 on), channel 1 enabled at volume 0 with the boot "ding" envelope finished and
frequency 0x7C1, NR50 = 0x77, NR51 = 0xF3, length disabled on all channels ([[ADR-0007 Post-boot state instead of a boot ROM]]).

## DMG quirks implemented

Each is exercised by a blargg `dmg_sound` ROM:

- extra length clock when the length-enable bit is turned on during a length-clocking half of the sequencer;
- trigger with a zero length counter reloads the maximum length;
- sweep negate and overflow rules (a trigger can disable the channel immediately; a negate-to-add switch disables);
- NR43 shift 14 or 15 stops the LFSR;
- envelope extra tick when triggered before step 7; "zombie mode" NRx2 writes while the channel runs; a stopped
  envelope stays stopped;
- square trigger keeps the low two bits of the frequency timer;
- wave RAM access: while the wave channel plays, CPU access to wave RAM works only in a short window around the
  channel's own read (a 2 T-cycle window in the code) and is redirected to the byte the channel uses; a trigger
  while playing corrupts wave RAM (`corrupt_wave_ram`);
- power off clears the registers but keeps the length counters (DMG behaviour) and wave RAM; while off, length
  registers (NRx1) stay writable.

## CGB differences implemented (M11, PR 3)

Source: Pan Docs (Audio, Audio details, CGB registers) and the blargg `cgb_sound` ROMs, which pass. Two flags in `ModelSpec` (`SoundQuirks`, see [[model module]]):

- `length_follows_power`: powering off also zeroes the length counters (a trigger then reloads the full length), and while the power is off writes to NRx1 are ignored; on the DMG the counters survive and NRx1 stays writable;
- `wave_access_window` off: while channel 3 plays, the CPU reads and writes the byte the channel is currently playing at any time (no 2 T-cycle window, no 0xFF reads), and a trigger while playing does not corrupt wave RAM.

PCM12 (0xFF76) holds the digital output of channel 1 in bits 0-3 and channel 2 in bits 4-7; PCM34 (0xFF77) channel 3 in bits 0-3 and channel 4 in bits 4-7. They are read only, exist on the Cgb model only (open bus on the DMG) and read 0 for a channel that is off or has its DAC off. They are built from the same `output()` values the mixer uses, so they cost nothing per sample.

## Mixing and output

Each channel has a DAC: DAC off contributes 0, DAC on maps 0..15 to a signed value centred on 0 (`15 - 2 * level`).
NR51 pans each channel to left and right, NR50 scales each side by volume + 1. An averaging downsampler (a
fractional accumulator over T-cycles) turns the 4,194,304 Hz mix into the host sample rate, then a high-pass filter
with a cutoff of about 15 Hz removes the DC offset. Details in [[apu module]].

## Not modelled

- Initial wave RAM contents and the post-boot state of a CGB differ from the DMG on hardware; the Cgb model starts with the DMG post-boot APU state and zeroed wave RAM.
- Any CGB sound difference not exercised by blargg `cgb_sound` (other revisions, the PCM value timing within a sample).
- Sub-sample duty phase after power-on (rejected in review).
- Analogue effects beyond the high-pass filter.
