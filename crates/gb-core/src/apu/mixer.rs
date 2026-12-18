use crate::audio::{MAX_SAMPLE_RATE, MIN_SAMPLE_RATE};

const T_CYCLES_PER_SECOND: u32 = 4_194_304;
const SAMPLE_SCALE: i32 = 32;
const DAC_CENTER: i32 = 15;
const HPF_FRAC_BITS: i64 = 16;
const HPF_COEFF_NUMERATOR: u32 = 6_176_000;
const HPF_MIN_COEFF: i64 = 1;
const HPF_MAX_COEFF: i64 = 1 << HPF_FRAC_BITS;
const VOLUME_MASK: u8 = 0x07;
const LEFT_VOLUME_SHIFT: u8 = 4;
#[cfg(feature = "save-state")]
const MAX_ACCUM_COUNT: i32 = 1024;
#[cfg(feature = "save-state")]
const MAX_ACCUM: i32 = 480 * MAX_ACCUM_COUNT;
#[cfg(feature = "save-state")]
const MAX_CAP: i64 = 1 << 31;

#[cfg_attr(feature = "save-state", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Mixer {
    #[cfg_attr(feature = "save-state", serde(skip))]
    sample_rate: u32,
    phase: u32,
    accum_left: i32,
    accum_right: i32,
    accum_count: i32,
    cap_left: i64,
    cap_right: i64,
    #[cfg_attr(feature = "save-state", serde(skip))]
    hpf_coeff: i64,
}

impl Mixer {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let clamped_rate = sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let hpf_coeff =
            i64::from(HPF_COEFF_NUMERATOR / clamped_rate).clamp(HPF_MIN_COEFF, HPF_MAX_COEFF);
        Self {
            sample_rate: clamped_rate,
            phase: 0,
            accum_left: 0,
            accum_right: 0,
            accum_count: 0,
            cap_left: 0,
            cap_right: 0,
            hpf_coeff,
        }
    }

    #[cfg(feature = "save-state")]
    pub(super) fn is_valid(&self) -> bool {
        self.phase < T_CYCLES_PER_SECOND
            && (0..=MAX_ACCUM_COUNT).contains(&self.accum_count)
            && (-MAX_ACCUM..=MAX_ACCUM).contains(&self.accum_left)
            && (-MAX_ACCUM..=MAX_ACCUM).contains(&self.accum_right)
            && (-MAX_CAP..=MAX_CAP).contains(&self.cap_left)
            && (-MAX_CAP..=MAX_CAP).contains(&self.cap_right)
    }

    #[cfg(feature = "save-state")]
    pub(super) fn keep_output_rate_of(&mut self, live: &Mixer) {
        self.sample_rate = live.sample_rate;
        self.hpf_coeff = live.hpf_coeff;
    }

    pub(crate) fn push_t_cycle(
        &mut self,
        channels: [Option<u8>; 4],
        nr50: u8,
        nr51: u8,
    ) -> Option<[i16; 2]> {
        let mut left_sum: i32 = 0;
        let mut right_sum: i32 = 0;
        for (i, &ch) in channels.iter().enumerate() {
            let Some(val) = ch else {
                continue;
            };
            let analog = DAC_CENTER - 2 * i32::from(val);
            if (nr51 & (1 << (i + 4))) != 0 {
                left_sum += analog;
            }
            if (nr51 & (1 << i)) != 0 {
                right_sum += analog;
            }
        }
        let left_vol = i32::from((nr50 >> LEFT_VOLUME_SHIFT) & VOLUME_MASK) + 1;
        let right_vol = i32::from(nr50 & VOLUME_MASK) + 1;
        self.accum_left += left_sum * left_vol;
        self.accum_right += right_sum * right_vol;
        self.accum_count += 1;

        self.phase += self.sample_rate;
        if self.phase < T_CYCLES_PER_SECOND {
            return None;
        }
        self.phase -= T_CYCLES_PER_SECOND;

        let count = self.accum_count.max(1);
        let avg_left = (self.accum_left / count) * SAMPLE_SCALE;
        let avg_right = (self.accum_right / count) * SAMPLE_SCALE;
        self.accum_left = 0;
        self.accum_right = 0;
        self.accum_count = 0;

        Self::step_capacitor(&mut self.cap_left, avg_left, self.hpf_coeff);
        Self::step_capacitor(&mut self.cap_right, avg_right, self.hpf_coeff);

        Some([
            Self::remove_dc(avg_left, self.cap_left),
            Self::remove_dc(avg_right, self.cap_right),
        ])
    }

    fn remove_dc(sample: i32, cap: i64) -> i16 {
        let cap = (cap >> HPF_FRAC_BITS) as i32;
        (sample - cap).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    }

    fn step_capacitor(cap: &mut i64, target: i32, hpf_coeff: i64) {
        let diff = (i64::from(target) << HPF_FRAC_BITS) - *cap;
        let step = (diff * hpf_coeff) >> HPF_FRAC_BITS;
        if step != 0 {
            *cap += step;
        } else if diff != 0 {
            *cap += diff.signum();
        }
    }
}
