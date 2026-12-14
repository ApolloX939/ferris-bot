//! What the bot needs to know to join a server.

pub struct Settings {
    pub address: String,
    pub name: String,
    pub password: String,
}

impl Settings {
    /// Reads the settings through `var`, such as from the environment.
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let required = |key: &str| {
            var(key)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{key} is not set: add it to .env"))
        };
        Ok(Self {
            address: required("FERRIS_ADDR")?,
            name: required("FERRIS_NAME")?,
            password: required("FERRIS_PASS")?,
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
}
