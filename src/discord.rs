use std::sync::mpsc::{self, Sender};
use std::time::{SystemTime, UNIX_EPOCH};
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

pub enum RpcCmd {
    Update {
        details: String,
        state: String,
        image_url: String,
    },
    Clear,
}

pub struct DiscordRpc {
    tx: Sender<RpcCmd>,
}

impl DiscordRpc {
    pub fn new(client_id: &'static str) -> Self {
        let (tx, rx) = mpsc::channel::<RpcCmd>();
        std::thread::spawn(move || {
            let mut client: Option<DiscordIpcClient> = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    RpcCmd::Update { details, state, image_url } => {
                        if client.is_none() {
                            if let Ok(mut c) = DiscordIpcClient::new(client_id) {
                                if c.connect().is_ok() {
                                    client = Some(c);
                                }
                            }
                        }
                        if let Some(c) = client.as_mut() {
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs() as i64)
                                .unwrap_or(0);
                            let mut act = activity::Activity::new()
                                .activity_type(activity::ActivityType::Listening)
                                .details(&details)
                                .state(&state)
                                .timestamps(activity::Timestamps::new().start(now));
                            let short_url = if image_url.len() > 250 && image_url.contains("/thumb/") {
                                if let Some(rest) = image_url.split("/thumb/").nth(1) {
                                    if let Some(last_slash) = rest.rfind('/') {
                                        format!("https://upload.wikimedia.org/wikipedia/commons/{}", &rest[..last_slash])
                                    } else { image_url.clone() }
                                } else { image_url.clone() }
                            } else {
                                image_url.clone()
                            };
                            let fallback_img = "https://upload.wikimedia.org/wikipedia/commons/thumb/8/89/The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg/500px-The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg";
                            let img = if !short_url.is_empty() && short_url.len() <= 255 {
                                short_url.as_str()
                            } else {
                                fallback_img
                            };
                            act = act.assets(
                                activity::Assets::new()
                                    .large_image(img)
                                    .large_text("AD Quran"),
                            );
                            if c.set_activity(act).is_err() {
                                client = None;
                            }
                        }
                    }
                    RpcCmd::Clear => {
                        if let Some(c) = client.as_mut() {
                            let _ = c.clear_activity();
                        }
                    }
                }
            }
        });
        Self { tx }
    }

    pub fn update(&self, details: String, state: String, image_url: String) {
        let _ = self.tx.send(RpcCmd::Update { details, state, image_url });
    }

    pub fn clear(&self) {
        let _ = self.tx.send(RpcCmd::Clear);
    }
}
