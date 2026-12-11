use std::net::SocketAddr;
use serde::Deserialize;
use once_cell::sync::Lazy;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub server: Server,
    pub oauth: OAuth,
    pub general: General,
}

#[derive(Debug, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Deserialize)]
pub struct General {
    pub dev: bool,
    pub secure_cookies: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct OAuth {
    pub base_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

impl Server {
    pub fn addr(&self) -> SocketAddr {
        format!("{}:{}", self.host, self.port)
            .parse()
            .expect("Invalid socket address")
    }
}

pub static CONFIG: Lazy<Config> = Lazy::new(|| {
    let settings = config::Config::builder()
        .add_source(config::File::with_name("config"))
        .add_source(config::File::with_name("local").required(false))
        .add_source(config::Environment::with_prefix("APP"))
        .build()
        .expect("Failed to load config");

    settings.try_deserialize().expect("Invalid config")
});
