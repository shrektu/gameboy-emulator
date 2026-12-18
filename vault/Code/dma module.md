---
tags: [code, dma]
updated: 2026-12-17
---

# dma module

Part of [[Home]]; see [[gb-core overview]]. File: `crates/gb-core/src/dma.rs` (50 lines). Hardware: [[OAM DMA]].

## Responsibility

Hold register 0xFF46 and the transfer state machine. It owns no memory: it only says which source address
and OAM index to copy next, and whether a transfer is active. `bus` does the copying and the OAM blocking. The
module imports no other module.

## Type

```rust
pub(crate) struct Dma {
    register: u8,
    requested: Option<u8>,
    starting: Option<u8>,
    active: Option<(u8, u8)>,
}
```

Methods: `new()` (register 0xFF, nothing pending), `read() -> u8`, `write(value)` (stores the value and sets
`requested`), `is_active() -> bool`, `next_transfer() -> Option<(u16, u8)>`. Constants `DMA_BOOT_VALUE` (0xFF)
and `DMA_LENGTH` (160).

## Behaviour of next_transfer

Called once at the start of every M-cycle by `SystemBus::tick_m_cycle`. In order:

1. Take the current `active` pair `(source_page, index)` as the transfer to report.
2. If `index + 1 < 160`, keep it active with the next index (the transfer ends after index 159).
3. If `starting` holds a page, it becomes the new `active` pair `(page, 0)`; this replaces a running transfer
   (restart).
4. `requested` moves to `starting`.
5. Return the transfer of step 1 as `(source_page * 0x100 + index, index)`.

So a write needs two further `next_transfer` calls before it is active and a third before the first byte is
reported (timeline in [[OAM DMA]]).

## Tests

No unit tests of its own. The six mooneye OAM DMA ROMs (`oam_dma/basic`, `oam_dma/reg_read`,
`oam_dma_restart`, `oam_dma_start`, `oam_dma_timing` and, since M7, `oam_dma/sources-GS`) pass; many instruction-timing ROMs relied on it
([[Test results]]).

## Known gaps

- Only OAM is blocked while active; other buses are not ([[OAM DMA]]).
- `oam_dma/sources-GS` needs MBC5; it is covered and passes since M7.

## M11, PR 1

`new(register)` takes the initial FF46 value from `ModelSpec` (0xFF for Dmg, 0x00 for Cgb). The bus steps OAM DMA once per M-cycle on the CPU clock, so it runs twice as fast in real time in CGB double speed, and it stands still during a stall. In CGB mode a source page in 0xE0-0xFF reads the WRAM mirror (known gap, [[machine module]]).
