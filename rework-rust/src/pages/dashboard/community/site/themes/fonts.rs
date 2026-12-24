//! The fonts, and the sheet that brings them.

pub const FONTS: [&str; 20] = [
    "Open Sans",
    "Montserrat",
    "Rubik",
    "Lato",
    "Roboto",
    "Barlow",
    "Inter",
    "Nunito",
    "Poppins",
    "Merriweather",
    "Source Serif 4",
    "Fraunces",
    "Cinzel",
    "JetBrains Mono",
    "Press Start 2P",
    // Fonts of the first themes, kept for the settings already saved.
    "Space Grotesk",
    "Outfit",
    "Manrope",
    "DM Sans",
    "Orbitron",
];

/// The Google Fonts sheet holding both fonts of a theme.
pub fn font_sheet(font: &str, heading_font: &str) -> String {
    let mut families = vec![font];
    if heading_font != font {
        families.push(heading_font);
    }
    let asked: Vec<String> = families
        .iter()
        .map(|family| {
            let name = family.replace(' ', "+");
            // Google Fonts refuses the whole request for a weight a font lacks.
            match *family {
                "Press Start 2P" => format!("family={name}"),
                "Lato" | "Merriweather" => format!("family={name}:wght@400;700"),
                _ => format!("family={name}:wght@400;500;600;700"),
            }
        })
        .collect();
    format!(
        "https://fonts.googleapis.com/css2?{}&display=swap",
        asked.join("&")
    )
}
