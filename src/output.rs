// The render worker never waits for WinUSB. Send one transaction at a time.
// The next transaction uses the newest preview buffer, never a queue of frames.
use crate::panel::{self, Panel};
use std::sync::{
    mpsc::{sync_channel, SyncSender},
    Arc,
};
use std::time::Instant;

pub struct Transfer {
    pub open: bool,
    pub once: bool,
    pub close: bool,
    pub brightness: Option<u8>,
    pub frame: Option<Arc<Vec<u8>>>,
}
pub type Reply = Result<(bool, u128, bool), String>;
pub fn spawn(done: impl Fn(Reply) -> bool + Send + 'static) -> SyncSender<Transfer> {
    let (tx, rx) = sync_channel::<Transfer>(1);
    std::thread::spawn(move || {
        let mut device = None;
        while let Ok(job) = rx.recv() {
            let result = (|| {
                if job.close {
                    device = None;
                    return Ok((false, 0, true));
                }
                if job.open {
                    if panel::vendor_running() {
                        return Err("Сначала закройте TURZX".into());
                    }
                    device = Some(Panel::open()?);
                }
                let dev = device.as_mut().ok_or("Панель не подключена")?;
                let start = Instant::now();
                if let Some(n) = job.brightness {
                    dev.brightness(n)?
                }
                if let Some(frame) = &job.frame {
                    dev.image(frame)?
                }
                Ok((job.frame.is_some(), start.elapsed().as_millis(), false))
            })();
            if job.once || result.is_err() {
                device = None;
            }
            if !done(result) {
                break;
            }
        }
    });
    tx
}
