use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Punto {
    pub fecha: String,
    pub valor: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Serie {
    pub nombre: String,
    pub modo: String, // "rango" o "unico"
    pub puntos: Vec<Punto>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ResearchDocument {
    pub tipo_trabajo: String,
    pub variante: String,
    pub rol_archivo: String, // "Datos" o "Datos a comparar"
    pub series: Vec<Serie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadatos_extra: Option<serde_json::Value>,
}

#[derive(Debug)]
pub enum IngestionError {
    JsonError(serde_json::Error),
    ValidationError(String),
}

impl std::fmt::Display for IngestionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestionError::JsonError(e) => write!(f, "JSON error: {}", e),
            IngestionError::ValidationError(e) => write!(f, "Validation error: {}", e),
        }
    }
}

impl std::error::Error for IngestionError {}

/// Valida e ingiere un documento JSON de investigación en 3 niveles:
/// Nivel 1: Parseo JSON sintáctico válido.
/// Nivel 2: Estructura y campos obligatorios (tipo_trabajo, variante, rol_archivo, series).
/// Nivel 3: Validación de tipos y reglas de negocio (rol_archivo en ["Datos", "Datos a comparar"], modo de serie en ["rango", "unico"], puntos con fecha y valor).
pub fn ingest_research_json(json_str: &str) -> Result<ResearchDocument, IngestionError> {
    let doc: ResearchDocument = serde_json::from_str(json_str).map_err(IngestionError::JsonError)?;

    // Nivel 3 Validation
    if doc.rol_archivo != "Datos" && doc.rol_archivo != "Datos a comparar" {
        return Err(IngestionError::ValidationError(format!(
            "rol_archivo inválido: '{}'. Debe ser 'Datos' o 'Datos a comparar'.",
            doc.rol_archivo
        )));
    }

    for (s_idx, serie) in doc.series.iter().enumerate() {
        if serie.modo != "rango" && serie.modo != "unico" {
            return Err(IngestionError::ValidationError(format!(
                "Serie [{}] '{}' tiene modo inválido: '{}'. Debe ser 'rango' o 'unico'.",
                s_idx, serie.nombre, serie.modo
            )));
        }

        if serie.puntos.is_empty() {
            return Err(IngestionError::ValidationError(format!(
                "Serie [{}] '{}' no contiene puntos.",
                s_idx, serie.nombre
            )));
        }

        for (p_idx, punto) in serie.puntos.iter().enumerate() {
            if punto.fecha.trim().is_empty() {
                return Err(IngestionError::ValidationError(format!(
                    "Serie [{}] '{}', punto [{}] tiene fecha vacía.",
                    s_idx, serie.nombre, p_idx
                )));
            }
        }
    }

    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ingest_valid_research_document() {
        let json_data = r#"{
            "tipo_trabajo": "Research",
            "variante": "Quant",
            "rol_archivo": "Datos",
            "series": [
                {
                    "nombre": "Precio Cierre",
                    "modo": "rango",
                    "puntos": [
                        { "fecha": "2026-01-01", "valor": 100.5 },
                        { "fecha": "2026-01-02", "valor": 101.0 }
                    ]
                }
            ],
            "metadatos_extra": { "fuente": "MT5" }
        }"#;

        let result = ingest_research_json(json_data);
        assert!(result.is_ok());
        let doc = result.unwrap();
        assert_eq!(doc.tipo_trabajo, "Research");
        assert_eq!(doc.variante, "Quant");
        assert_eq!(doc.rol_archivo, "Datos");
        assert_eq!(doc.series.len(), 1);
        assert_eq!(doc.series[0].puntos.len(), 2);
    }

    #[test]
    fn test_ingest_invalid_syntax() {
        let bad_json = r#"{ "tipo_trabajo": "Research", }"#;
        let result = ingest_research_json(bad_json);
        assert!(matches!(result, Err(IngestionError::JsonError(_))));
    }

    #[test]
    fn test_ingest_invalid_rol_archivo() {
        let json_data = r#"{
            "tipo_trabajo": "Research",
            "variante": "Quant",
            "rol_archivo": "Invalido",
            "series": [
                {
                    "nombre": "Test",
                    "modo": "rango",
                    "puntos": [{ "fecha": "2026-01-01", "valor": 1.0 }]
                }
            ]
        }"#;
        let result = ingest_research_json(json_data);
        assert!(matches!(result, Err(IngestionError::ValidationError(_))));
    }

    #[test]
    fn test_ingest_invalid_serie_modo() {
        let json_data = r#"{
            "tipo_trabajo": "Research",
            "variante": "Quant",
            "rol_archivo": "Datos",
            "series": [
                {
                    "nombre": "Test",
                    "modo": "invalido_modo",
                    "puntos": [{ "fecha": "2026-01-01", "valor": 1.0 }]
                }
            ]
        }"#;
        let result = ingest_research_json(json_data);
        assert!(matches!(result, Err(IngestionError::ValidationError(_))));
    }
}
