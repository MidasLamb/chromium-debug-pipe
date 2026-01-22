use command_fds::{CommandFdExt, FdMapping};
use serde_json::json;
use std::io::pipe;
use std::io::{PipeReader, PipeWriter, Write};
use std::process::Command;

fn main() {
    let mut chromium = ChromiumWithDebugPipes::new();
    let input = json!({
        "id": 1,
        "method": "Target.getTargets"
    });
    chromium.send_message(input);
    let msg = chromium.read_message();
    let pretty = serde_json::to_string_pretty(&msg).unwrap();
    println!("{}", pretty);
}

struct ChromiumWithDebugPipes {
    chromium: std::process::Child,
    write_pipe: PipeWriter,
    read_pipe: PipeReader,
}

impl Drop for ChromiumWithDebugPipes {
    fn drop(&mut self) {
        self.chromium.kill().unwrap();
        self.chromium.wait().unwrap();
    }
}

impl ChromiumWithDebugPipes {
    fn new() -> Self {
        let (read_pipe3, write_pipe3) = pipe().expect("Failed to create pipe");
        let (read_pipe4, write_pipe4) = pipe().expect("Failed to create pipe");
        let mut cmd = Command::new("chromium");
        cmd.arg("--remote-debugging-pipe");
        cmd.arg("--headless");
        cmd.fd_mappings(vec![
            FdMapping {
                parent_fd: read_pipe3.into(),
                child_fd: 3,
            },
            FdMapping {
                parent_fd: write_pipe4.into(),
                child_fd: 4,
            },
        ])
        .expect("There should not be an error setting up fd mappings");
        let child = cmd
            .spawn()
            .expect("Failed to start Chromium with remote debugging");
        Self {
            chromium: child,
            write_pipe: write_pipe3,
            read_pipe: read_pipe4,
        }
    }
    fn send_message(&mut self, message: serde_json::Value) {
        let message_str = message.to_string();
        self.write_pipe
            .write_all(message_str.as_bytes())
            .expect("Failed to write to pipe");
        // Thanks to the discussion in:
        // https://github.com/cyrus-and/chrome-remote-interface/issues/381
        // apparently we need to write a null byte to signal end of message.
        self.write_pipe
            .write_all(&[0])
            .expect("Failed to write to pipe");
        self.write_pipe.flush().unwrap();
    }

    fn read_message(&mut self) -> serde_json::Value {
        let mut deserializer = serde_json::Deserializer::from_reader(&self.read_pipe);
        let res: serde_json::Value = serde::de::Deserialize::deserialize(&mut deserializer)
            .expect("Failed to read from pipe");
        res
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_chromium_with_debug_pipes() {
        let mut chromium = ChromiumWithDebugPipes::new();

        let input = json!({
            "id": 72072,
            "method": "Target.getTargets"
        });
        chromium.send_message(input);
        let msg = chromium.read_message();

        dbg!(&msg);
        // Make sure we get the same id back as we sent.
        assert_eq!(msg["id"], json!(72072));
    }
}
