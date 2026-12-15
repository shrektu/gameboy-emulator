const DMA_BOOT_VALUE: u8 = 0xFF;
const DMA_LENGTH: u8 = 160;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dma {
    register: u8,
    requested: Option<u8>,
    starting: Option<u8>,
    active: Option<(u8, u8)>,
}

impl Dma {
    pub(crate) fn new() -> Dma {
        Dma {
            register: DMA_BOOT_VALUE,
            requested: None,
            starting: None,
            active: None,
        }
    }

    pub(crate) fn read(&self) -> u8 {
        self.register
    }

    pub(crate) fn write(&mut self, value: u8) {
        self.register = value;
        self.requested = Some(value);
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn next_transfer(&mut self) -> Option<(u16, u8)> {
        let transfer = self.active.take();
        if let Some((source_page, index)) = transfer {
            let next_index = index.wrapping_add(1);
            if next_index < DMA_LENGTH {
                self.active = Some((source_page, next_index));
            }
        }
        if let Some(page) = self.starting.take() {
            self.active = Some((page, 0));
        }
        self.starting = self.requested.take();

        transfer.map(|(source_page, index)| (u16::from_be_bytes([source_page, index]), index))
    }
}
