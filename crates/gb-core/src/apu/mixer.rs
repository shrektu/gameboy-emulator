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

pub(crate) struct Mixer {
    sample_rate: u32,
    phase: u32,
    accum_left: i32,
    accum_right: i32,
    accum_count: i32,
    cap_left: i64,
    cap_right: i64,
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
