//! Errores de la consulta de actualizaciones, en inglés.

use crate::actualizaciones::ErrorActualizacion;

pub(crate) fn texto(e: &ErrorActualizacion) -> String {
    match e {
        ErrorActualizacion::Red(detalle) => format!("could not query GitHub: {detalle}"),
        ErrorActualizacion::LimiteDePeticiones => {
            "GitHub has rate-limited the requests; try again later".to_string()
        }
        ErrorActualizacion::RespuestaInesperada(estado) => {
            format!("GitHub responded with status {estado}")
        }
        ErrorActualizacion::RespuestaDemasiadoGrande => {
            "the GitHub response is too large".to_string()
        }
        ErrorActualizacion::DatosInvalidos => "the GitHub response cannot be parsed".to_string(),
        ErrorActualizacion::EtiquetaInvalida => {
            "the latest version tag has an invalid format; no command is shown".to_string()
        }
        ErrorActualizacion::UrlNoPermitida => "the URL is not allowed".to_string(),
    }
}
