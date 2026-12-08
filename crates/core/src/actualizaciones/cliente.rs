//! Cliente HTTP real de la última release, sobre `reqwest` con rustls.

use std::time::Duration;

use reqwest::header::{ACCEPT, HeaderValue};
use reqwest::{Client, StatusCode, redirect};
use url::Url;

use super::error::ErrorActualizacion;
use super::{ClienteReleases, ReleaseRemota};

const URL_POR_DEFECTO: &str = "https://api.github.com/repos/me-re-ba/gitmereba/releases/latest";
const TIEMPO_CONEXION: Duration = Duration::from_secs(10);
const TIEMPO_TOTAL: Duration = Duration::from_secs(20);
/// Tope de la respuesta: el JSON de una release ocupa pocos KiB.
const MAX_BYTES: usize = 256 * 1024;

/// Consulta `releases/latest` sin token y sin reintentos.
pub struct ClienteGithubReleases {
    cliente: Client,
    url: Url,
}

impl ClienteGithubReleases {
    /// Cliente contra el repositorio oficial.
    pub fn nuevo() -> Result<Self, ErrorActualizacion> {
        Self::con_url(URL_POR_DEFECTO)
    }

    /// Cliente con otra URL, para pruebas. `http` solo se admite en loopback.
    pub fn con_url(url: &str) -> Result<Self, ErrorActualizacion> {
        let url = Url::parse(url).map_err(|_| ErrorActualizacion::UrlNoPermitida)?;
        let permitida = match url.scheme() {
            "https" => true,
            "http" => matches!(
                url.host_str(),
                Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
            ),
            _ => false,
        };
        if !permitida || !url.username().is_empty() || url.password().is_some() {
            return Err(ErrorActualizacion::UrlNoPermitida);
        }
        let cliente = Client::builder()
            .user_agent("gitmereba")
            .connect_timeout(TIEMPO_CONEXION)
            .timeout(TIEMPO_TOTAL)
            .redirect(politica_redireccion())
            .build()
            .map_err(|e| ErrorActualizacion::Red(e.without_url().to_string()))?;
        Ok(Self { cliente, url })
    }
}

/// Hasta 3 redirecciones y solo hacia `https`: una redirección a otro esquema se detiene y
/// acaba como respuesta inesperada.
fn politica_redireccion() -> redirect::Policy {
    redirect::Policy::custom(|intento| {
        if intento.previous().len() >= 3 {
            intento.error("demasiadas redirecciones")
        } else if intento.url().scheme() != "https" {
            intento.stop()
        } else {
            intento.follow()
        }
    })
}

impl ClienteReleases for ClienteGithubReleases {
    async fn ultima(&self) -> Result<ReleaseRemota, ErrorActualizacion> {
        let mut respuesta = self
            .cliente
            .get(self.url.clone())
            .header(
                ACCEPT,
                HeaderValue::from_static("application/vnd.github+json"),
            )
            .send()
            .await
            .map_err(|e| ErrorActualizacion::Red(e.without_url().to_string()))?;
        let estado = respuesta.status();
        if estado == StatusCode::FORBIDDEN || estado == StatusCode::TOO_MANY_REQUESTS {
            return Err(ErrorActualizacion::LimiteDePeticiones);
        }
        if !estado.is_success() {
            return Err(ErrorActualizacion::RespuestaInesperada(estado.as_u16()));
        }
        if respuesta
            .content_length()
            .is_some_and(|n| n > MAX_BYTES as u64)
        {
            return Err(ErrorActualizacion::RespuestaDemasiadoGrande);
        }
        let mut cuerpo: Vec<u8> = Vec::new();
        while let Some(trozo) = respuesta
            .chunk()
            .await
            .map_err(|e| ErrorActualizacion::Red(e.without_url().to_string()))?
        {
            if cuerpo.len() + trozo.len() > MAX_BYTES {
                return Err(ErrorActualizacion::RespuestaDemasiadoGrande);
            }
            cuerpo.extend_from_slice(&trozo);
        }
        serde_json::from_slice(&cuerpo).map_err(|_| ErrorActualizacion::DatosInvalidos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    async fn servidor(r: ResponseTemplate) -> (MockServer, ClienteGithubReleases) {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("user-agent", "gitmereba"))
            .respond_with(r)
            .mount(&s)
            .await;
        let c = ClienteGithubReleases::con_url(&s.uri()).expect("url");
        (s, c)
    }

    #[tokio::test]
    async fn lee_la_release() {
        let (_s, c) = servidor(ResponseTemplate::new(200).set_body_string(
            r#"{"tag_name":"v1.0.0","body":"hola","prerelease":false,"draft":false,"otro":1}"#,
        ))
        .await;
        let r = c.ultima().await.expect("ok");
        assert_eq!(r.tag_name, "v1.0.0");
    }

    #[tokio::test]
    async fn limite_y_errores_http() {
        let (_s, c) = servidor(ResponseTemplate::new(403)).await;
        assert_eq!(
            c.ultima().await,
            Err(ErrorActualizacion::LimiteDePeticiones)
        );
        let (_s, c) = servidor(ResponseTemplate::new(500)).await;
        assert_eq!(
            c.ultima().await,
            Err(ErrorActualizacion::RespuestaInesperada(500))
        );
    }

    #[tokio::test]
    async fn no_sigue_redirecciones_fuera_de_https() {
        let (s, c) = servidor(
            ResponseTemplate::new(302).insert_header("location", "http://127.0.0.1:9/otra"),
        )
        .await;
        assert_eq!(
            c.ultima().await,
            Err(ErrorActualizacion::RespuestaInesperada(302))
        );
        drop(s);
    }

    #[tokio::test]
    async fn rechaza_respuesta_enorme_y_json_roto() {
        let (_s, c) =
            servidor(ResponseTemplate::new(200).set_body_string("x".repeat(MAX_BYTES + 1))).await;
        assert_eq!(
            c.ultima().await,
            Err(ErrorActualizacion::RespuestaDemasiadoGrande)
        );
        let (_s, c) = servidor(ResponseTemplate::new(200).set_body_string("{no json")).await;
        assert_eq!(c.ultima().await, Err(ErrorActualizacion::DatosInvalidos));
    }

    #[test]
    fn rechaza_urls_no_permitidas() {
        for u in [
            "http://example.com/x",
            "ftp://127.0.0.1/",
            "https://u:p@api.github.com/x",
            "no es url",
        ] {
            assert!(ClienteGithubReleases::con_url(u).is_err(), "{u}");
        }
    }
}
