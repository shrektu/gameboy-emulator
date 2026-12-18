pub const BACKUP_COUNT: usize = 3;
const T_CYCLES_PER_SECOND: u64 = 4_194_304;
const MIN_PLAY_SECONDS: u64 = 60;
const MIN_PLAY_CYCLES: u64 = MIN_PLAY_SECONDS * T_CYCLES_PER_SECOND;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupRule {
    loaded_ram: Option<Vec<u8>>,
    played_cycles: u64,
}

impl BackupRule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ran(&mut self, t_cycles: u64) {
        self.played_cycles = self.played_cycles.saturating_add(t_cycles);
    }

    pub fn needs_backup(&self, ram: &[u8]) -> bool {
        match self.loaded_ram.as_deref() {
            None => true,
            Some(loaded) => loaded != ram && self.played_cycles >= MIN_PLAY_CYCLES,
        }
    }

    pub fn loaded(&mut self, ram: &[u8]) {
        self.loaded_ram = Some(ram.to_vec());
        self.played_cycles = 0;
    }
}

pub fn same_ram(saved: &[u8], ram: &[u8]) -> bool {
    saved.get(..ram.len()) == Some(ram)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRESS: [u8; 2] = [0x42, 0x01];
    const FIRST_LOADED: [u8; 2] = [0x10, 0x20];
    const TOUCHED: [u8; 2] = [0x10, 0x21];
    const SECOND_LOADED: [u8; 2] = [0x30, 0x40];
    const JUST_UNDER_A_MINUTE: u64 = MIN_PLAY_CYCLES - 1;

    #[test]
    fn backup_follows_the_first_load_then_waits_for_a_minute_of_play() {
        let mut rule = BackupRule::new();
        assert!(rule.needs_backup(&PROGRESS));

        rule.loaded(&FIRST_LOADED);
        assert!(!rule.needs_backup(&FIRST_LOADED));

        rule.ran(JUST_UNDER_A_MINUTE);
        assert!(!rule.needs_backup(&TOUCHED));
        rule.ran(1);
        assert!(rule.needs_backup(&TOUCHED));
        assert!(!rule.needs_backup(&FIRST_LOADED));

        rule.loaded(&SECOND_LOADED);
        assert!(!rule.needs_backup(&TOUCHED));
    }

    #[test]
    fn a_save_with_a_clock_footer_still_matches_its_ram() {
        let mut saved = PROGRESS.to_vec();
        saved.extend_from_slice(&[9; 48]);
        assert!(same_ram(&saved, &PROGRESS));
        assert!(!same_ram(&saved, &TOUCHED));
    }
}
