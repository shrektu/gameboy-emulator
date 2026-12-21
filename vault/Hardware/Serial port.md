---
tags: [hardware, serial]
updated: 2026-12-21
---

# Serial port

Part of [[Home]]. Reference for SB and SC as modelled. Code: [[serial module]] (`serial.rs`).

## Registers

| Address | Name | Behaviour in the core |
| --- | --- | --- |
| 0xFF01 | SB | Serial data; reads and writes store directly |
| 0xFF02 | SC | Bit 7 transfer start, bit 0 internal clock; reads with unused bits 1-6 set (`| 0x7E`); on the CGB model bit 1 is the fast clock and reads as written (`| 0x7C`), initial value 0x03 |

## Transfer as modelled

- A write to SC with both bit 7 and bit 0 set starts a transfer: the current SB byte is stored as the output
  byte and a countdown of 4096 T-cycles begins (`TRANSFER_CYCLES`; 512 cycles per bit times 8 bits, derived).
- A transfer runs only while SC bits 7 and 0 are both set: any SC write that clears either bit cancels the
  countdown (fixed in M1 review). The output byte, already captured, stays available to the host.
- When the countdown ends: SB becomes 0xFF (no link partner) in one step, bit 7 of SC is cleared, and the
  SERIAL interrupt is reported to the bus ([[Interrupts]]). SB does not shift bit by bit during the transfer.
- A transfer with an external clock (bit 0 clear) never starts by itself; with a link partner attached it completes when the partner's master transfer arrives (below).
- The host reads the output through `GameBoy::take_serial_output()`, which returns the byte once
  ([[machine module]]). The output is a single slot: the host must drain it after every `step`. That is safe
  for step-by-step hosts because a transfer lasts 4096 T-cycles, far longer than one step. A serial sink is
  planned with `run_frame` in M3.

## How test ROMs print

blargg ROMs write each character to SB and then 0x81 to SC. The test harness collects bytes via
`take_serial_output()` and stops when the text contains "Passed" or "Failed" ([[Test suites]]).

## Not modelled

- A link partner bit by bit; since M12 PR 3 a host can exchange whole bytes (below).
- Bit-by-bit SB shifting (known gap, a review finding rejected for M1), serial clock speeds (CGB).
- A transfer started while another is counting restarts the countdown and replaces the output byte.
- The output byte is captured when the transfer starts, not when it ends. Open question: whether any test ROM
  relies on the difference.

## M11, PR 1

On the CGB model a transfer with SC bit 1 set counts 128 cycles instead of 4,096. The countdown runs on the CPU clock: twice as fast in real time in double speed, and stopped during a speed-switch stall ([[CGB speed switch]]).

## M12, PR 3: a second console

On a real cable the master (internal clock) shifts SB out while the slave (external clock, SC bit 7 set) shifts its SB in, so each console ends with the other's byte, bit 7 of SC clears and SERIAL is requested on both. The core does this per byte through the host:

- The master's byte goes to the host when the transfer starts; the transfer ends no earlier than 4096 T-cycles (128 with the CGB fast clock) and only after the partner's byte has been delivered; until then SC bit 7 stays set and the CPU runs on.
- A slave takes the master's byte when it arrives and answers with its own SB. A console that has not set SC bit 7 does not take the byte and answers 0xFF. Pan Docs does not describe this case; it says that with no partner "the input bit on a master will start to read 1", so the master receives 0xFF bytes, and that is what the answer is.
- Without a link attached nothing changes; with the link lost or removed while a master waits, the transfer ends with 0xFF.
- Hosts: a test wires two machines by hand; the desktop app does it over TCP ([[gb-desktop link module]]). The browser has no link.
