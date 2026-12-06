//! Errores de la consulta de actualizaciones.

/// Error al consultar o interpretar la última versión publicada.
///
/// Los mensajes están pensados para mostrarse al usuario y no incluyen datos ajenos sin
/// validar (la etiqueta de la release nunca se copia a un mensaje).
#[derive(Debug, Clone, thiserror::Error, PartialEq)]
pub enum ErrorActualizacion {
    /// Fallo de red o de conexión.
    #[error("no se pudo consultar GitHub: {0}")]
    Red(String),
    /// 403 o 429: límite de peticiones de la API sin token.
    #[error("GitHub ha limitado las peticiones; inténtalo de nuevo más tarde")]
    LimiteDePeticiones,
    /// Respuesta HTTP que no es un éxito.
    #[error("GitHub respondió con el estado {0}")]
    RespuestaInesperada(u16),
    /// La respuesta supera el tamaño máximo admitido.
    #[error("la respuesta de GitHub es demasiado grande")]
    RespuestaDemasiadoGrande,
    /// JSON malformado o con campos de tipo inesperado.
    #[error("la respuesta de GitHub no se puede interpretar")]
    DatosInvalidos,
    /// La etiqueta de la release no cumple el formato `vMAYOR.MENOR.PARCHE`.
    #[error(
        "la etiqueta de la última versión no tiene un formato válido; no se muestra ningún comando"
    )]
    EtiquetaInvalida,
    /// La URL indicada no cumple la política de esquemas y hosts permitidos.
    #[error("la URL no está permitida")]
    UrlNoPermitida,
}
