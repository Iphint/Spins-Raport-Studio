//! Brand images (PNG) & Monotype Corsiva TTF compiled directly into the Rust binary.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::sync::OnceLock;

pub const MONOTYPE_CORSIVA_TTF: &[u8] = include_bytes!("../../../assets/MonotypeCorsiva.ttf");
pub const LOGO_SPINS_SEAL_PNG: &[u8] = include_bytes!("../../../assets/logo_spins_seal_wm.png");
pub const LOGO_SPINS_CAMBRIDGE_PNG: &[u8] =
    include_bytes!("../../../assets/logo_spins_cambridge_dark_opt.png");
pub const LOGO_IT_STAFF_PNG: &[u8] = include_bytes!("../../../assets/logo_it_staff_opt.png");

pub fn logo_seal_data_uri() -> &'static str {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(|| format!("data:image/png;base64,{}", STANDARD.encode(LOGO_SPINS_SEAL_PNG)))
}

pub fn logo_cambridge_dark_data_uri() -> &'static str {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(|| {
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(LOGO_SPINS_CAMBRIDGE_PNG)
        )
    })
}

pub fn logo_it_staff_data_uri() -> &'static str {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(|| format!("data:image/png;base64,{}", STANDARD.encode(LOGO_IT_STAFF_PNG)))
}

pub fn corsiva_font_face_css() -> &'static str {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(|| {
        let b64 = STANDARD.encode(MONOTYPE_CORSIVA_TTF);
        format!(
            "@font-face {{\n  font-family: 'Monotype Corsiva';\n  src: url('data:font/ttf;base64,{b64}') format('truetype');\n  font-weight: 400;\n  font-style: normal;\n}}\n"
        )
    })
}
