use image::DynamicImage;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc;

type FetchResult = (String, Result<DynamicImage, String>);

/// Non-blocking thumbnail downloader and protocol cache for inline terminal images.
/// Auto-detects Kitty / iTerm2 on terminals like Warp, and falls back to half-blocks.
pub struct MediaCache {
    enabled: bool,
    client: Client,
    picker: Picker,
    cache: HashMap<String, StatefulProtocol>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    tx: mpsc::UnboundedSender<FetchResult>,
    rx: mpsc::UnboundedReceiver<FetchResult>,
}

impl MediaCache {
    pub fn new(enabled: bool) -> Self {
        let picker = if enabled {
            Picker::from_query_stdio().unwrap_or_else(|_| Picker::from_fontsize((8, 16)))
        } else {
            Picker::from_fontsize((8, 16))
        };
        let (tx, rx) = mpsc::unbounded_channel();
        let client = Client::builder()
            .user_agent(concat!("xui/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            enabled,
            client,
            picker,
            cache: HashMap::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Name of the active graphics protocol (e.g. `Kitty`, `Iterm2`, `Sixel`, `Halfblocks`).
    pub fn protocol_name(&self) -> String {
        format!("{:?}", self.picker.protocol_type())
    }

    /// Drains any completed thumbnail downloads into the protocol cache.
    pub fn poll_ready(&mut self) {
        while let Ok((url, result)) = self.rx.try_recv() {
            self.in_flight.remove(&url);
            match result {
                Ok(img) => {
                    let proto = self.picker.new_resize_protocol(img);
                    self.cache.insert(url, proto);
                }
                Err(_) => {
                    self.failed.insert(url);
                }
            }
        }
    }

    /// Starts an async download for `url` if not already cached, in-flight, or failed.
    pub fn request(&mut self, url: &str) {
        if !self.enabled
            || self.cache.contains_key(url)
            || self.in_flight.contains(url)
            || self.failed.contains(url)
        {
            return;
        }
        let url_owned = url.to_string();
        self.in_flight.insert(url_owned.clone());
        let client = self.client.clone();
        let tx = self.tx.clone();

        tokio::spawn(async move {
            let fetched = async {
                let resp = client
                    .get(&url_owned)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("HTTP {}", resp.status()));
                }
                let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
                tokio::task::spawn_blocking(move || {
                    image::load_from_memory(&bytes).map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())?
            }
            .await;

            let _ = tx.send((url_owned, fetched));
        });
    }

    pub fn is_loading(&self, url: &str) -> bool {
        self.in_flight.contains(url)
    }

    pub fn is_failed(&self, url: &str) -> bool {
        self.failed.contains(url)
    }

    pub fn get_mut(&mut self, url: &str) -> Option<&mut StatefulProtocol> {
        self.cache.get_mut(url)
    }
}
