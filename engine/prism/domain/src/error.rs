#[derive(Debug, Clone, PartialEq, Eq)]
pub enum P2AError {
    Decode {
        message: String,
    },
    UnsupportedSourceVersion {
        save_version: u32,
        game_version: String,
    },
    UnsupportedSaveFormat {
        found: u64,
    },
    InvalidSaveMarkers {
        message: String,
    },
    WorldValidation {
        code: &'static str,
        field: String,
    },
    CadastreValidation {
        code: &'static str,
        entity_id: Option<String>,
    },
    Geometry {
        code: &'static str,
        entity_id: Option<String>,
    },
}
