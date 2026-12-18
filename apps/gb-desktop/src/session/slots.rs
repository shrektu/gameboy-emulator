use std::time::Instant;

use gb_host::slot::{self, Slot, SlotFile};

use super::{FRAME_DURATION, Session, lock};
use crate::battery;
use crate::slots::{Notice, SlotFailure};

impl Session {
    pub(super) fn save_slot(&mut self, slot: Slot) {
        let notice = match self.write_slot(slot) {
            Ok(()) => Notice::done(format!("Saved state to slot {}", slot.number())),
            Err(err) => Notice::failure(format!("Could not save to slot {}: {err}", slot.number())),
        };
        self.report(notice);
    }

    pub(super) fn load_slot(&mut self, slot: Slot) {
        let notice = match self.read_slot(slot) {
            Ok(()) => Notice::done(format!("Loaded state from slot {}", slot.number())),
            Err(err) => Notice::failure(format!("Could not load slot {}: {err}", slot.number())),
        };
        self.report(notice);
    }

    fn write_slot(&mut self, slot: Slot) -> Result<(), SlotFailure> {
        self.pause.sync_rtc(self.origin.elapsed(), &mut self.gb);
        let bytes = slot::capture(&self.gb, battery::unix_timestamp_now())?;
        self.slots.write(slot, &bytes)
    }

    fn read_slot(&mut self, slot: Slot) -> Result<(), SlotFailure> {
        let bytes = self.slots.read(slot)?;
        let file = SlotFile::parse(&bytes)?;
        slot::check(&self.gb, &file)?;
        self.keep_battery_backup()?;
        slot::apply(
            &mut self.gb,
            &mut self.sink,
            &file,
            battery::unix_timestamp_now(),
        )?;
        self.settle_after_load();
        Ok(())
    }

    fn keep_battery_backup(&mut self) -> Result<(), SlotFailure> {
        if self.battery.is_none() || !self.backup_rule.needs_backup(self.gb.cartridge_ram()) {
            return Ok(());
        }
        self.pause.sync_rtc(self.origin.elapsed(), &mut self.gb);
        let Some(battery) = self.battery.as_mut() else {
            return Ok(());
        };
        battery.save_if_dirty(&self.gb, self.origin);
        battery.write_backup(&self.gb).map_err(SlotFailure::Backup)
    }

    fn settle_after_load(&mut self) {
        self.backup_rule.loaded(self.gb.cartridge_ram());
        self.gb.set_buttons(self.buttons);
        self.flush_audio();
        self.pause.restart(self.origin.elapsed());
        self.clear_debug_goal();
        if let Some(control) = self.debug.as_mut() {
            control.sync(self.gb.cpu_state());
        }
        self.publish_frame();
        self.publish_debug();
        self.deadline = Instant::now() + FRAME_DURATION;
    }

    fn flush_audio(&self) {
        if let Some(audio) = self.active_audio() {
            audio.drain();
            audio.set_muted(self.pause.is_paused());
        }
    }

    fn report(&self, notice: Notice) {
        *lock(&self.ui.notice) = Some(notice);
        self.request_repaint();
    }
}
