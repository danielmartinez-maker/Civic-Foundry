//! Spanish presentation of the keyboard dialog; command IDs remain in prism_game.
use crate::tutorial_language::Language;

fn spanish(text: &str) -> Option<&'static str> {
    Some(match text {
        "Build without a mouse" => "Construir sin ratón",
        "Map" => "Mapa",
        "Time and city" => "Tiempo y ciudad",
        "Panels" => "Paneles",
        "Tools" => "Herramientas",
        "Mark the next cell" => "Marcar la siguiente casilla",
        "Use the tool there; roads need a start and an end" => {
            "Usar la herramienta allí; las calles necesitan inicio y fin"
        }
        "Stop" => "Cancelar",
        "Undo" => "Deshacer",
        "Redo" => "Rehacer",
        "Move" => "Mover",
        "Nearer" => "Acercar",
        "Farther" => "Alejar",
        "Turn left" => "Girar a la izquierda",
        "Turn right" => "Girar a la derecha",
        "Go to the middle" => "Ir al centro",
        "Tilt up, in 3D" => "Inclinar hacia arriba, en 3D",
        "Tilt down, in 3D" => "Inclinar hacia abajo, en 3D",
        "Pause or go on" => "Pausar o continuar",
        "Slower" => "Más lento",
        "Faster" => "Más rápido",
        "Save" => "Guardar",
        "Show these keys" => "Mostrar estos atajos",
        "Move left" => "Mover a la izquierda",
        "Move right" => "Mover a la derecha",
        "Move up" => "Mover hacia arriba",
        "Move down" => "Mover hacia abajo",
        "City" => "Ciudad",
        "Transit" => "Transporte público",
        "Economy" => "Economía",
        "Housing" => "Vivienda",
        "Budget" => "Presupuesto",
        "News" => "Noticias",
        "Search" => "Buscar",
        "City panel" => "Panel de ciudad",
        "Transit panel" => "Panel de transporte público",
        "Economy panel" => "Panel de economía",
        "Housing panel" => "Panel de vivienda",
        "Budget panel" => "Panel de presupuesto",
        "News panel" => "Panel de noticias",
        "Search panel" => "Panel de búsqueda",
        "Inspect" => "Inspeccionar",
        "Local road" => "Calle local",
        "Collector road" => "Vía colectora",
        "Arterial road" => "Vía arterial",
        "Traffic signal" => "Semáforo",
        "Roundabout" => "Glorieta",
        "Toll point" => "Punto de peaje",
        "Residential zone" => "Zona residencial",
        "Apartment zone" => "Zona de departamentos",
        "Commercial zone" => "Zona comercial",
        "Mixed-use zone" => "Zona de uso mixto",
        "Industrial zone" => "Zona industrial",
        "Policy area" => "Área normativa",
        "Power plant" => "Central eléctrica",
        "Water works" => "Planta de agua",
        "Landfill" => "Vertedero",
        "Heating plant" => "Central de calefacción",
        "Fire station" => "Estación de bomberos",
        "Police station" => "Estación de policía",
        "Clinic" => "Clínica",
        "Hospital" => "Hospital",
        "Elementary school" => "Escuela primaria",
        "High school" => "Escuela secundaria",
        "Waste depot" => "Centro de residuos",
        "Recycling center" => "Centro de reciclaje",
        "College" => "Universidad",
        "Library" => "Biblioteca",
        "Shelter" => "Albergue",
        "Cemetery" => "Cementerio",
        "Crematorium" => "Crematorio",
        "Pocket park" => "Parque pequeño",
        "Playground" => "Área de juegos",
        "Sports court" => "Cancha deportiva",
        "Hotel" => "Hotel",
        "Grand hotel" => "Gran hotel",
        "Stadium" => "Estadio",
        "Transit stop" => "Parada de transporte",
        "Metro station" => "Estación de metro",
        "Bus depot" => "Depósito de autobuses",
        "Rail yard" => "Patio ferroviario",
        "Bulldoze" => "Demoler",
        "That shortcut is not available." => "Ese atajo no está disponible.",
        "Another action already uses that shortcut." => "Otra acción ya usa ese atajo.",
        "Unknown action." => "Acción desconocida.",
        _ => return None,
    })
}

/// Translate display labels and known binding refusals, not IDs.
pub fn label(language: Language, text: &str) -> &str {
    if language == Language::Spanish {
        spanish(text).unwrap_or(text)
    } else {
        text
    }
}

pub fn chord(language: Language, key: &str) -> String {
    if language == Language::English {
        return key.to_owned();
    }
    match key {
        "Space" => "Espacio".into(),
        "Arrows" => "Flechas".into(),
        "ArrowLeft" => "Flecha izquierda".into(),
        "ArrowRight" => "Flecha derecha".into(),
        "ArrowUp" => "Flecha arriba".into(),
        "ArrowDown" => "Flecha abajo".into(),
        "Home" => "Inicio".into(),
        "PageUp" => "Re Pág".into(),
        "PageDown" => "Av Pág".into(),
        "Enter" => "Intro".into(),
        "Unassigned" => "Sin atajo".into(),
        "Shift + arrows" => "Mayús + flechas".into(),
        "Shift + 7 or /" => "Mayús + 7 o /".into(),
        _ => key.replace("Shift", "Mayús"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_game::keys::{bindings::commands, list};

    #[test]
    fn all_shortcut_labels_have_an_explicit_spanish_translation() {
        for (_, name) in commands() {
            assert!(spanish(name).is_some(), "{name}");
        }
        for section in list() {
            assert!(spanish(section.title).is_some(), "{}", section.title);
            for (key, name) in section.keys {
                assert!(spanish(name).is_some(), "{name}");
                assert_eq!(chord(Language::English, &key), key);
            }
        }
        assert_eq!(chord(Language::Spanish, "Shift+I"), "Mayús+I");
    }
}
