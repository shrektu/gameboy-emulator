use std::thread;
use std::time::{Duration, Instant};

use super::support::{Console, Patch};
use super::{LinkHandle, LinkStatus};

const ENTRY_POINT: usize = 0x0100;
const COUNTER_ADDR: usize = 0xC000;
const SAMPLE_SPAN: Duration = Duration::from_secs(4);
const SAMPLE_EVERY: Duration = Duration::from_millis(10);
const WARM_UP: Duration = Duration::from_millis(500);

fn program(start: u8) -> Vec<u8> {
    vec![
        0x21, 0x00, 0xC0, 0x3E, 0x55, 0xE0, 0x01, 0x3E, start, 0xE0, 0x02, 0xF0, 0x02, 0xCB, 0x7F,
        0x20, 0xFA, 0x34, 0x18, 0xEF,
    ]
}

fn rate(console: &Console) -> f64 {
    let mut last = console.byte(COUNTER_ADDR).unwrap_or(0);
    let mut total = 0u64;
    let started = Instant::now();
    while started.elapsed() < SAMPLE_SPAN {
        thread::sleep(SAMPLE_EVERY);
        if let Some(now) = console.byte(COUNTER_ADDR) {
            total += u64::from(now.wrapping_sub(last));
            last = now;
        }
    }
    total as f64 / started.elapsed().as_secs_f64()
}

#[test]
#[ignore = "measurement, run by hand"]
fn measure_link_throughput() {
    let mut host = LinkHandle::host(0, None).expect("host");
    let mut joiner = LinkHandle::join(format!("127.0.0.1:{}", host.port()), None);
    let host_link = host.take_session_link().expect("link");
    let joiner_link = joiner.take_session_link().expect("link");
    while host.status() != LinkStatus::Linked || joiner.status() != LinkStatus::Linked {
        thread::sleep(Duration::from_millis(1));
    }
    let master_code = program(0x81);
    let slave_code = program(0x80);
    let master = Console::start(
        &[Patch {
            address: ENTRY_POINT,
            bytes: &master_code,
        }],
        host_link,
    );
    let slave = Console::start(
        &[Patch {
            address: ENTRY_POINT,
            bytes: &slave_code,
        }],
        joiner_link,
    );
    thread::sleep(WARM_UP);
    let master_rate = rate(&master);
    let slave_rate = rate(&slave);
    eprintln!("master {master_rate:.0} transfers/s, slave {slave_rate:.0} transfers/s");
    master.stop();
    slave.stop();
    host.close();
    joiner.close();
}
