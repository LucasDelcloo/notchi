//! Buscar en los ajustes: qué filas responden a lo escrito y en qué orden.
//! Las filas las trae la app (son las que dibuja cada sección).

/// Minúsculas y sin acentos: "musica" encuentra "Música".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Lo bien que responde una fila a `query`: menos es mejor, None si no.
/// Cada palabra tiene que estar en el título, la explicación o el nombre de
/// la sección, en cualquier orden.
pub fn rank(query: &str, title: &str, detail: &str, section: &str) -> Option<u32> {
    let (query, title, detail, section) = (fold(query), fold(title), fold(detail), fold(section));
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let starts = |w: &str| title.split(|c: char| !c.is_alphanumeric()).any(|t| t.starts_with(w));
    let mut worst = if title.starts_with(query.trim()) { 0 } else { 1 };
    for w in words {
        let r = if starts(w) {
            1
        } else if title.contains(w) {
            2
        } else if detail.contains(w) {
            3
        } else if section.contains(w) {
            4
        } else {
            return None;
        };
        if r > 1 {
            worst = worst.max(r);
        }
    }
    Some(worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_and_accents_do_not_matter() {
        assert_eq!(fold("Música y VÍDEO"), "musica y video");
        assert!(rank("musica", "Página Música", "", "").is_some());
        assert!(rank("DÍA", "Objetivo dia", "", "").is_some());
    }

    #[test]
    fn every_word_has_to_be_somewhere() {
        let row = |q| rank(q, "Open the notch", "When the pointer reaches it", "General");
        assert!(row("notch open").is_some());
        assert!(row("open pointer general").is_some());
        assert_eq!(row("open window"), None);
        assert_eq!(row("  "), None);
    }

    #[test]
    fn titles_come_before_explanations_and_sections() {
        let r = [
            rank("wat", "Water", "", "Pages"),
            rank("wat", "Daily water", "", "Pages"),
            rank("ate", "Daily water", "", "Pages"),
            rank("wat", "Goal", "How much water", "Pages"),
            rank("wat", "Sip size", "", "Water"),
        ]
        .map(Option::unwrap);
        assert!(r.windows(2).all(|w| w[0] < w[1]), "{r:?}");
    }
}
