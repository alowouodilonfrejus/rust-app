use std::fmt::Display;
use std::io::IsTerminal;

/// Petite palette ANSI, active uniquement sur un terminal et sans `NO_COLOR`.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    enabled: bool,
}

impl Palette {
    /// Détecte automatiquement si la couleur est utile.
    pub fn new(disabled_by_flag: bool) -> Self {
        let enabled = !disabled_by_flag
            && std::io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none();
        Self { enabled }
    }

    /// Vrai si les couleurs sont actives.
    pub fn enabled(self) -> bool {
        self.enabled
    }

    fn paint(self, code: &str, text: impl Display) -> String {
        if self.enabled {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    pub fn dim(self, text: impl Display) -> String {
        self.paint("2", text)
    }

    pub fn red(self, text: impl Display) -> String {
        self.paint("31", text)
    }

    pub fn red_bold(self, text: impl Display) -> String {
        self.paint("1;31", text)
    }

    pub fn green(self, text: impl Display) -> String {
        self.paint("32", text)
    }

    pub fn cyan(self, text: impl Display) -> String {
        self.paint("36", text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_palette_returns_plain_text() {
        let palette = Palette { enabled: false };

        assert_eq!(palette.red("erreur"), "erreur");
        assert_eq!(palette.dim("détail"), "détail");
    }

    #[test]
    fn enabled_palette_wraps_text_in_ansi_codes() {
        let palette = Palette { enabled: true };

        assert_eq!(palette.red("erreur"), "\x1b[31merreur\x1b[0m");
        assert_eq!(palette.green("ok"), "\x1b[32mok\x1b[0m");
        assert_eq!(palette.red_bold("urgent"), "\x1b[1;31murgent\x1b[0m");
    }
}
