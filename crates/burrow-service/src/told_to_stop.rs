//! How the service tells the core to stop: it closes the core's input. The input ends too when the service itself
//! ends, however it ends, so no core outlives its service.

use std::io::{self, Read};
use std::thread;

/// Calls `stop` once this process's input ends.
pub fn stop_when_input_ends(stop: impl FnOnce() + Send + 'static) -> io::Result<()> {
    stop_when_ended(io::stdin(), stop)
}

fn stop_when_ended(
    input: impl Read + Send + 'static,
    stop: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("told to stop".into())
        .spawn(move || {
            drain(input);
            stop();
        })?;
    Ok(())
}

/// Reads until the input ends or fails. Nothing is ever written to it: only its end means anything.
fn drain(mut input: impl Read) {
    let mut ignored = [0; 64];
    loop {
        match input.read(&mut ignored) {
            Ok(0) => return,
            Err(error) if error.kind() != io::ErrorKind::Interrupted => return,
            Ok(_) | Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::stop_when_ended;

    #[test]
    fn the_end_of_the_input_tells_the_core_to_stop() {
        let (stopped, told) = mpsc::channel();

        stop_when_ended(Cursor::new(b"anything".to_vec()), move || {
            stopped.send(()).expect("the test waits");
        })
        .expect("the thread starts");

        told.recv_timeout(Duration::from_secs(10))
            .expect("stop was called once the input ended");
    }
}
