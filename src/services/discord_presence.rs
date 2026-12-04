use discord_rich_presence::{activity::Activity, DiscordIpc, DiscordIpcClient};

pub struct DiscordPresence {
    client: DiscordIpcClient,
    connected: bool,
}

impl DiscordPresence {
    /// Connects to the local Discord IPC socket, degrading gracefully if unavailable.
    pub fn connect(client_id: &str) -> Self {
        let mut client = DiscordIpcClient::new(client_id);
        let connected = client.connect().is_ok();
        Self { client, connected }
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Updates Discord Rich Presence activity if connected; disables presence on error.
    pub fn update_activity(&mut self, state: &str, details: &str) -> Result<(), String> {
        if !self.connected {
            return Ok(());
        }

        let payload = Activity::new().state(state).details(details);
        if let Err(err) = self.client.set_activity(payload) {
            self.connected = false;
            return Err(err.to_string());
        }

        Ok(())
    }
}
