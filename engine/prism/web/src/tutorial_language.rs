//! Language for the First city tutorial. Other panels keep their own text.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub fn from_id(id: &str) -> Self {
        if id == "es" {
            Self::Spanish
        } else {
            Self::English
        }
    }

    pub fn id(self) -> &'static str {
        self.pick("en", "es")
    }

    pub fn pick(self, english: &'static str, spanish: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Spanish => spanish,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_choices_keep_english() {
        for id in ["", "en", "fr", "ES", " ", "Español"] {
            assert_eq!(Language::from_id(id), Language::English);
        }
        for language in [Language::English, Language::Spanish] {
            assert_eq!(Language::from_id(language.id()), language);
        }
    }
}
