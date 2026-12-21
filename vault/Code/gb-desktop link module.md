---
tags: [code, gb-desktop, link-cable, threads]
updated: 2026-12-21
---

# gb-desktop link module

Part of [[Home]]; see [[gb-desktop overview]]. Files: `apps/gb-desktop/src/link.rs`, `link/protocol.rs`, `link/net.rs`,
`link/pump.rs`, `link/ui.rs` and `link/tests.rs`. Decision and wire format: [[ADR-0015 Link cable over TCP]]. Core side: [[serial module]].

## Responsibility

Link two windows with a TCP connection, only after the user chose Host or Join, without ever blocking the emulator thread, and
turn a lost partner into a finished transfer instead of a hang.

## Types

- `LinkHandle` (UI side, held by `LinkUi` in `GbApp`): `host(port, ctx)` (binds `0.0.0.0`; port 0 picks a free one, used by the tests; a busy port
  returns the `io::Error`), `join(address, ctx)` (the thread resolves and connects, so the UI never waits), `port`, `status`,
  `take_session_link`, `close` (tests only; it joins the thread). Dropping it sends `Close` without joining.
- `SessionLink` (emulator thread side): `poll`, `wait(timeout)` (both return `Polled { Event, Empty, Gone }`), `send_transfer`, `send_reply`.
- `NetCommand { Transfer { byte, time }, Reply(u8), Answer(u8), Close }` goes to the writer (`Answer` is internal: the reader's automatic answer in a crossed transfer); both channels are bounded (`sync_channel`, 16 commands and 8 events) and every send is a `try_send`; `NetEvent { Linked, Transfer { byte, time }, Answer(u8), Lost }` comes back.
- `LinkStatus { Idle, Waiting { port }, Connecting(address), Linked, Lost, Failed(reason) }` in a `StatusCell` (a mutex that also asks egui for a repaint);
  `text()` gives "Waiting for a partner on port N", "Connecting to ...", "Linked", "Link lost" or "Link failed: ...".
- Constants: `DEFAULT_PORT` 5757 and `LINK_TIMEOUT` 1 s; in `pump.rs` `ANSWER_WAIT` 4 ms; in `net.rs` `READ_POLL` 20 ms (only the cadence of the timeout check), `ACCEPT_POLL` 20 ms, `HELLO_TIMEOUT` 2 s, `CONNECT_TIMEOUT` 3 s.

## Behaviour

- `protocol.rs`: `Message { Hello { version }, Transfer { byte, time }, Answer(u8) }`, 12-byte frames (protocol version 2) with the magic "GB", `encode` and `decode`
  (`FrameError` for a bad magic or kind).
- `net.rs`. Host: status Waiting, accept in a non-blocking loop that also watches for `Close` (a partner that fails the Hello is dropped and the host goes on waiting), close the listening socket, then serve. Join: status Connecting, connect with a timeout, Hello, serve. Serve (`thread::scope`): status Linked, send `Linked`; a writer thread blocks on the command channel (`recv_timeout` 20 ms, so it sees the end flag) and writes each frame at once (`Transfer` is sent only if none is outstanding and remembers its time; `Reply` only if a partner's transfer is owed; `Close` ends); the reader loop reads frames (they may arrive in pieces), and ends with `Lost` when the outstanding transfer is older than `LINK_TIMEOUT`, the socket fails or closes, a frame is bad, or the partner sends a second Transfer before our Answer. A Transfer from the partner becomes a `NetEvent::Transfer` (and is owed an Answer) unless a transfer of our own is outstanding; then it is answered at once with our own byte (the tie-break). An Answer completes the outstanding transfer and becomes `NetEvent::Answer`; with none outstanding it is dropped.
- `pump.rs`, `Pump` wraps the `SessionLink` for the session ([[gb-desktop session module]]): `apply` turns an event into core calls (`Linked` attaches the link,
  `Transfer` calls `receive_link_transfer` and sends the reply, `Answer` calls `receive_link_answer`, `Lost` detaches);
  `pump` drains the events and forwards the console's outgoing byte (also after every event and before every wait, so a transfer started in the last steps of a frame leaves at once); `wait` waits for one event for at most a given time; `await_answer` waits up to `ANSWER_WAIT`, once per transfer, for the answer to the byte just sent. A closed
  channel counts as `Lost`.
- Time synchronisation ([[ADR-0015 Link cable over TCP]]): `Pump` keeps the link clock (`advance` from the session after every piece, reset by `Linked`), stamps outgoing Transfers with it, and on an incoming Transfer calls `Host::catch_up` for the cycles the slave is behind the stamp through a signed `offset` (the clock minus the stamp at its previous delivery, `i128`), within `MAX_CATCH_UP_CYCLES` (two frames); beyond that the byte is delivered at once, `late_transfers` is counted and the offset is re-anchored so the next transfers catch up. While `Host::holding` is true (paused or stopped at a breakpoint) `pump` only moves events into the bounded `held` queue (handling `Lost` at once) and `wait` does nothing; the queue is applied in order on resume. `Host` is implemented by the `Session` (runs `render_piece` in steps of 32, publishes finished frames, adds the cycles to `backup_rule` and the frame deadline) and by `Machine` (plain steps, for the tests).
- `ui.rs`: `LinkUi` draws the menu "Link cable" (Host..., Join..., Disconnect), the dialogs (a form with a port or an address, an
  error line, Enter as Start or Connect; after a successful Host a window with the address to give to the other player and "Stop waiting"), starts and
  ends links, and gives the status as a `Notice` for the menu bar when no timed notice is shown. The LAN address comes from a UDP socket
  connected to 192.0.2.1 (nothing is sent); without a route the dialog says "<this computer's address>".
- `GbApp` ([[gb-desktop app module]]) disconnects the link in `close_rom`, so Close ROM, opening another ROM, dropping a file and
  quitting all end it; the session also gets `DetachLink`.

## Tests

`link/tests.rs`, over real TCP on 127.0.0.1 with an ephemeral port; every test closes its handles and joins the threads (no temp files, no socket left):
a byte both ways and `Lost` after the partner closes; crossed transfers swap the bytes; two real `GameBoy` machines running a
master and a slave program through the whole stack exchange SB both ways; a master completes with 0xFF within the timeout when the partner is dropped and when it never answers; a raw peer that sends a second Transfer before an Answer ends the link
([[Test suites]], [[Test results]]).

`link/sessions.rs` runs two real `Session` loops over loopback (helper `link/support.rs`): a master ROM sends 500 bytes with about 1 ms of emulated delay between them, a slave ROM re-arms SC in its serial interrupt handler; the slave's log must equal the bytes sent and the master's log the slave's replies, in order, with no 0xFF. `link/throughput.rs` is the ignored measurement.

## Known gaps

- The menu, the dialogs and a real window were not run in this change ([[Test results]]).
- No authentication and no encryption; the host port is open to the network while it waits.
- Pausing either window, or stopping it at a breakpoint, for more than the one-second timeout drops the link.
- A console that is more than two frames behind its partner's clock (a stall of about 33 ms or more) is not caught up; its partner may get 0xFF. `Pump::late_transfers` counts this. `link/throughput.rs` (ignored; `cargo test -p gb-desktop measure_link -- --ignored --nocapture`) measures about 1000 transfers per second for both consoles.
- A connect to an address that does not answer occupies the connecting thread for up to 3 s (the UI is not blocked; Disconnect takes effect after it).
