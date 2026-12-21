---
tags: [adr, decision, link-cable, serial, m12]
updated: 2026-12-21
---

# ADR-0015 Link cable over TCP

Status: accepted (M12, PR 3 of 3). Part of [[Home]]. Related: [[serial module]], [[Serial port]], [[gb-desktop link module]],
[[gb-desktop session module]], [[ADR-0014 Save state format and loading rules]], [[ADR-0001 Rust with one no_std core]].

## Context

Two consoles on a cable exchange one byte per transfer: the master shifts its SB out on its own clock while the slave shifts its SB
in on the master's clock, so both end with the other's byte. The emulator has to do the same between two windows, possibly on two
PCs, with these limits: the core is `no_std`, has no clock and no I/O and never blocks; the emulator thread of the desktop app must
never wait for a socket; nothing may listen on the network unless the user asked; a lost partner must never freeze a game; and
the browser build must stay as it is.

## Options considered

- A fully synchronous lock-step link (both cores advance together, byte by byte): exact, but one slow or paused window stops the
  other, and it needs a blocking read in the emulator thread.
- Modelling the wire bit by bit (clock and data lines) between the cores: exact timing, far more traffic and state for no
  benefit on a network with milliseconds of latency.
- A byte exchange: the master hands its byte to the host, the host brings the partner's byte back, the core completes the transfer
  when it has it. The CPU runs on while the master waits. Chosen.
- A networking crate (`tokio`, `laminar`, `matchbox`): no new dependency was wanted for four-byte messages; `std::net` is enough.

## Decision

Core ([[serial module]]):

- The host attaches a link with `GameBoy::set_link_attached(true)` (host state, never saved). Detached, the port behaves exactly as
  before: an internal-clock transfer ends after its cycles with SB 0xFF, and `take_serial_output` still returns the byte.
- Attached, an internal-clock transfer hands its byte to the host (`take_link_transfer`) and completes when the host delivers the
  partner's answer (`receive_link_answer`), but never before its normal cycles (4096 T-cycles, 128 with the CGB fast clock): then SB
  holds the answer, SC bit 7 clears and SERIAL is requested. The CPU keeps running; the game just sees a slower transfer.
- The partner's transfer arrives with `receive_link_transfer(byte)`, which returns the byte to answer with at once. If SC has bit 7 set
  and bit 0 clear (external clock, waiting), the console takes the byte into SB, clears bit 7, requests SERIAL and answers with its
  old SB. In every other case (transfer bit clear, or the console is itself a master) it answers 0xFF and changes nothing: Pan Docs
  does not say what a slave that is not ready does, but it says a master with nothing on the line reads 0xFF, which is what the
  answer is. The answer always goes back at once, so a master never waits for a partner that is merely not ready.
- Nothing about the link is saved: the serialized `Serial` has exactly the fields it had before (`FORMAT_VERSION` stays 1, so states saved by
  earlier builds, including browser slots, still load; a test pins the byte layout and loads a state written by the previous
  serializer). The wait is a runtime flag. On load the port derives it: a started internal-clock transfer is always given at least one
  cycle, so a state saved while a master waited (or a crafted state with the start bits set and no cycles left) ends its transfer with 0xFF
  and can never leave one that does not end. The attached flag is host state and survives a load.
- Detaching releases a waiting master the same way: it ends with 0xFF within a cycle.

Desktop ([[gb-desktop link module]]):

- Only after Link cable > Host… or Join…. Host binds `0.0.0.0` on a port (default 5757, `DEFAULT_PORT`), shows the LAN address
  found by a UDP `connect` to a documentation address (no packet is sent), and accepts one partner; the listening socket is closed as
  soon as the partner is in. Join connects to `host:port` (port defaults to 5757).
- Per link: a network thread that reads the socket and a writer thread that blocks on its command channel, so a byte from the
  emulator thread is on the wire at once. They talk to the emulator thread over two bounded channels (`sync_channel`; 16 commands,
  8 events) and the emulator thread only uses `try_recv`, `recv_timeout` and `try_send`, so it never blocks and a misbehaving peer
  can never make a queue grow.
- The emulator thread runs a linked frame in pieces of 64 steps and pumps the link between pieces, forwards a byte the moment its
  console starts a transfer, and, once per transfer, waits up to 4 ms (`ANSWER_WAIT`) for the answer instead of running on. A frame is a
  burst much faster than real time, so the wait costs no pacing; the answer usually arrives in the same burst and the next
  transfer can start in it. While the thread sleeps to the frame deadline it waits on the event channel (`recv_timeout`), so
  a partner's transfer is answered and an answer is stored at once; the game's own code sees it in its next burst.
- Wire protocol, version 2. Every message is 12 bytes: `0x47 0x42` ("GB"), a kind, a value, and a little-endian 64-bit time (the master's emulated time in a Transfer, 0 in the others).
  - kind 1, Hello, value = protocol version; each side sends it first and waits up to 2 s for the other's; a different version or
    a bad magic ends the link with a message;
  - kind 2, Transfer, value = the master's SB byte, time = the master's link clock when the byte was handed over;
  - kind 3, Answer, value = the answer byte.
  Every Transfer gets exactly one Answer. An Answer that arrives with no transfer waiting is dropped. At most one Transfer is
  outstanding in each direction: a second Transfer from the peer before our Answer has gone back is a protocol error and ends the
  link (`Lost`); our own second transfer command while one is outstanding is ignored.
- Emulated-time synchronisation. Each console keeps a link clock: the emulated T-cycles (fixed clock, so double speed does not skew
  it) since the link came up; both clocks start at 0 when the console applies `Linked`. A Transfer carries the master's clock. A slave
  whose clock is behind the stamp first runs its own emulation up to it (on the emulator thread, in steps of 32 instructions, through
  the same video and audio sinks as a normal frame, publishing a picture whenever a frame ends), then delivers the byte and
  answers; so a slave that was asleep between its bursts has run its game, and re-armed SC, by the time the master's next byte
  arrives, as it would on a real cable where both consoles run at once. A slave that is ahead of the stamp answers at once. The stamp is
  mapped into the slave's timeline with a signed offset (the slave's clock minus the stamp at the previous delivery, kept as an
  `i128` so no u64 path overflows or drops a negative value): the slave always runs at least the master's gap between two transfers
  before the next delivery. The catch-up has a bound, two frames of cycles (`MAX_CATCH_UP_CYCLES`); beyond it (a window that was
  stalled for more than about 33 ms, a pause under a second, Host or Join applied after a pause, a stall over four frames that
  resets the pacing deadline) the slave delivers at once without catching up and the master may get 0xFF, but the offset is
  re-anchored on that delivery, so the next transfers catch up normally and the link recovers. The
  event is counted (`Pump::late_transfers`, printed when the link ends).
- Pacing absorbs the running ahead: the cycles run in a catch-up are added to the frame deadline, so the thread sleeps that much longer
  and emulated time still follows wall time without drift and without a frame run twice. While a link is up the sleep to the deadline
  is cut into slices of 8 ms; between them the thread handles commands and does the per-frame housekeeping (debugger snapshot, battery
  autosave), because a partner that sends back to back keeps pushing the deadline away and the thread would otherwise never get to
  its main loop.
- Tie-break: both sides may start a master transfer at the same moment. A side that gets a Transfer while its own transfer is waiting
  answers it with its own outgoing byte, without asking its console. Both transfers then complete with the partner's byte, a clean
  swap, as if one transfer had gone each way on the cable. The rule has no host or joiner role, so it is the same on both sides.
  (A host-wins rule was considered and dropped: it needs the loser to remember to answer the winner, and a joiner transfer that
  crosses the host's reply could then be left with no answer.)
- Timeout: a transfer with no Answer within one second (`LINK_TIMEOUT`), a closed or broken connection, or an unreadable message ends
  the link. The network thread reports `Lost`; the emulator thread detaches the link, which completes a waiting master with 0xFF, and
  the menu bar shows "Link lost". The game goes on alone.
- Pausing: a paused window, or one stopped in the debugger, does not advance and its state does not change because of the link: the
  pump moves incoming events into a bounded queue (`held`) without applying them (no catch-up, no delivery, no answer), and applies
  them in order on resume. `Lost` and a closed channel are still handled at once, also while paused (the paused loop polls every 50
  ms when a link exists). The other side's waiting master times out after one second and the link is lost; a pause shorter than that is
  invisible apart from the late transfers it causes. A paused window never blocks.
- Breakpoints: a debugger stop ends a catch-up at once (`Session::halted`), the transfer being delivered is still delivered and
  answered, later events are held, and the session pauses at exactly that state; nothing is pumped between a stop and the pause.
- The Host and Join text field takes keyboard focus when the dialog opens, so typing and Enter work without a click.
- Closing the window, Close ROM, opening another ROM and Disconnect send `Close`; the thread shuts the socket and ends.
- A link that comes up while a game is in the middle of a transfer finishes that transfer with 0xFF; games start link transfers when
  the player chooses the link mode, after the link is up.

## Consequences

- Throughput. Measured with two real session loops over loopback (the ignored test `link/throughput.rs`, two consoles that
  transfer back to back): 65 and 66 per second at the first version, then about 1000 per second for the master but only 300 to 530
  received by the slave (the rest were answered 0xFF: a slave that is asleep between bursts had not re-armed, which was data
  loss), and with the time synchronisation about 1000 per second for both (hardware: 1024).
- A stalled window: a console that is more than two frames behind its partner's clock (a stall of more than about 33 ms, for
  example on a machine that is heavily overloaded) is not caught up and its partner may get 0xFF. The CI test passes in 24 of 24 runs
  with 8 copies in parallel on 8 cores and fails sometimes with 16 copies.
- Pausing either window, or stopping it at a breakpoint, for longer than `LINK_TIMEOUT` drops the link: a window that does not run
  does not answer, and the other side's waiting master times out. There is no authentication and no encryption; the listening port is
  open to the local network while the host waits.
- No browser link: the page has no sockets, and a WebRTC or WebSocket relay is a separate project.
- Game Boy Printer and infrared stay out of scope.
