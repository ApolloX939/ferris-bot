//! What the bot needs to know to join a server.

use std::net::{Ipv4Addr, SocketAddr};

pub struct Settings {
    pub address: String,
    pub name: String,
    pub password: String,
    /// Where viewers are accepted.
    pub viewer_address: SocketAddr,
}

impl Settings {
    /// Reads the settings through `var`, such as from the environment.
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let optional = |key: &str| var(key).filter(|value| !value.is_empty());
        let required =
            |key: &str| optional(key).ok_or_else(|| format!("{key} is not set: add it to .env"));
        let viewer_address = match optional("FERRIS_VIEWER_ADDR") {
            Some(address) => address.parse().map_err(|_| {
                format!("FERRIS_VIEWER_ADDR must be IP:PORT, such as 0.0.0.0:30100, not {address}")
            })?,
            None => (Ipv4Addr::LOCALHOST, 0).into(),
        };
        Ok(Self {
            address: required("FERRIS_ADDR")?,
            name: required("FERRIS_NAME")?,
            password: required("FERRIS_PASS")?,
            viewer_address,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(&str, &str); 3] = [
        ("FERRIS_ADDR", "localhost:30000"),
        ("FERRIS_NAME", "ferris"),
        ("FERRIS_PASS", "secret"),
    ];

    fn read(vars: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::read(|key| {
            vars.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn all_three_are_read() {
        let settings = read(&ALL).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(settings.address, "localhost:30000");
        assert_eq!(settings.name, "ferris");
        assert_eq!(settings.password, "secret");
    }

    #[test]
    fn a_missing_one_is_named() {
        for (missing, _) in ALL {
            let vars: Vec<_> = ALL.into_iter().filter(|(n, _)| *n != missing).collect();
            let error = read(&vars).err().expect("incomplete settings");
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn an_empty_one_counts_as_missing() {
        for (empty, _) in ALL {
            let vars = ALL.map(|(n, v)| (n, if n == empty { "" } else { v }));
            let error = read(&vars).err().expect("incomplete settings");
            assert!(error.contains(empty), "{error}");
        }
    }

    fn read_with_viewer_address(value: &str) -> Result<Settings, String> {
        let mut vars = ALL.to_vec();
        vars.push(("FERRIS_VIEWER_ADDR", value));
        read(&vars)
    }

    #[test]
    fn viewers_are_local_on_any_port_by_default() {
        for settings in [read(&ALL), read_with_viewer_address("")] {
            let settings = settings.unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(settings.viewer_address.to_string(), "127.0.0.1:0");
        }
    }

    #[test]
    fn the_viewer_address_can_be_set() {
        for address in ["0.0.0.0:30100", "[::1]:4000"] {
            let settings =
                read_with_viewer_address(address).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(settings.viewer_address.to_string(), address);
        }
    }

    #[test]
    fn a_bad_viewer_address_is_explained() {
        for bad in ["30100", "0.0.0.0", "nowhere:1", "1.2.3.4:99999"] {
            let error = read_with_viewer_address(bad).err().expect("bad address");
            assert!(error.contains("FERRIS_VIEWER_ADDR"), "{error}");
        }
    }
}
