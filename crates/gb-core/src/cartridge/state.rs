use core::ops::{Deref, DerefMut};

use super::{Cartridge, Mapper};

impl Mapper {
    pub(crate) fn is_valid(&self, live: &Mapper) -> bool {
        match (self, live) {
            (Mapper::RomOnly(_), Mapper::RomOnly(_)) => true,
            (Mapper::Mbc1(loaded), Mapper::Mbc1(live)) => loaded.is_valid(live),
            (Mapper::Mbc2(loaded), Mapper::Mbc2(live)) => loaded.is_valid(live),
            (Mapper::Mbc3(loaded), Mapper::Mbc3(live)) => loaded.is_valid(live),
            (Mapper::Mbc5(loaded), Mapper::Mbc5(live)) => loaded.is_valid(live),
            _ => false,
        }
    }
}

impl<R: Deref<Target = [u8]>, S: DerefMut<Target = [u8]>> Cartridge<R, S> {
    pub(crate) fn mapper(&self) -> &Mapper {
        &self.mapper
    }

    pub(crate) fn restore_mapper(&mut self, mapper: Mapper) {
        self.mapper = mapper;
    }

    pub(crate) fn rom(&self) -> &[u8] {
        &self.rom
    }

    pub(crate) fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.ram[..self.header.ram_size()]
    }
}
