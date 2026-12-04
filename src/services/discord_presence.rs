use discord_rich_presence::{activity::Activity, DiscordIpc, DiscordIpcClient};

pub struct DiscordPresence {
    client: DiscordIpcClient,
    connected: bool,
}

impl DiscordPresence {
    /// Connects to the local Discord IPC socket; logs and degrades gracefully on failure.
    pub fn connect(client_id: &str) -> Self {
        let mut client = DiscordIpcClient::new(client_id);
        let connected = match client.connect() {
            Ok(()) => true,
            Err(err) => {
                eprintln!("Failed to connect to Discord: {err}");
                false
            }
        };

        Self { client, connected }
    }

    /// Updates Discord Rich Presence activity if connected; logs and disables on failure.
    pub fn update_activity(&mut self, state: &str, details: &str) {
        if !self.connected {
            return;
        }

        let payload = Activity::new().state(state).details(details);
        if let Err(err) = self.client.set_activity(payload) {
            eprintln!("Failed to update Discord activity: {err}");
            self.connected = false;
        }
    }
}
