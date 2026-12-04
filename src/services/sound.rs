use std::io::Cursor;
use std::thread;

use rodio::{Decoder, DeviceSinkBuilder, Player};

const END_SESSION_AUDIO: &[u8] = include_bytes!("../../end-time.mp3");

/// Plays the embedded session-completion sound asynchronously on a background thread.
///
/// Audio device or decode failures are ignored so playback never blocks or crashes the TUI.
pub fn play_session_end() {
    thread::spawn(|| {
        let _ = play_bytes(END_SESSION_AUDIO);
    });
}

fn play_bytes(bytes: &'static [u8]) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut handle = DeviceSinkBuilder::open_default_sink()?;
    handle.log_on_drop(false);
    let player = Player::connect_new(handle.mixer());
    let source = Decoder::new(Cursor::new(bytes))?;
    player.append(source);
    player.sleep_until_end();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_mp3_decodes_cleanly() {
        let decoder = Decoder::new(Cursor::new(END_SESSION_AUDIO));
        assert!(decoder.is_ok(), "embedded end-time.mp3 should decode");
    }
}
