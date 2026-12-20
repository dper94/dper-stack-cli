use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

pub struct Check<T> {
    result: Receiver<Option<T>>,
}

pub enum CheckStatus<T> {
    Pending,
    Finished(Option<T>),
}

impl<T: Send + 'static> Check<T> {
    pub fn start(work: impl FnOnce() -> Option<T> + Send + 'static) -> Self {
        let (sender, result) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(work());
        });
        Self { result }
    }

    pub fn poll(&mut self) -> CheckStatus<T> {
        match self.result.try_recv() {
            Ok(found) => CheckStatus::Finished(found),
            Err(TryRecvError::Empty) => CheckStatus::Pending,
            Err(TryRecvError::Disconnected) => CheckStatus::Finished(None),
        }
    }

    pub fn wait(self, limit: Duration) -> Option<T> {
        self.result.recv_timeout(limit).ok().flatten()
    }
}
