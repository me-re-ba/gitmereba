//! Consulta de actualizaciones: busca la última release publicada y genera el bloque de
//! comandos que el usuario pega en su terminal.
//!
//! La aplicación nunca descarga ni ejecuta nada de fuera: solo interpreta un JSON, valida
//! la etiqueta con un patrón estricto y construye el bloque únicamente con la versión ya
//! validada.

mod bloque;
mod cliente;
mod error;
mod version;

pub use bloque::Instalacion;
pub use cliente::ClienteGithubReleases;
pub use error::ErrorActualizacion;
pub use version::Version;

use serde::Deserialize;

use crate::idioma::Idioma;

/// Máximo de caracteres de las notas que se muestran.
const MAX_NOTAS: usize = 4000;

/// Campos de interés de `releases/latest`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseRemota {
    /// Etiqueta sin validar.
    pub tag_name: String,
    /// Notas de la release (Markdown de origen; aquí se tratan como texto).
    #[serde(default)]
    pub body: Option<String>,
    /// Marcada como prerelease.
    #[serde(default)]
    pub prerelease: bool,
    /// Borrador.
    #[serde(default)]
    pub draft: bool,
}

/// Fuente de la última release, sustituible por un doble en las pruebas.
#[allow(async_fn_in_trait)]
pub trait ClienteReleases {
    /// Última release publicada.
    async fn ultima(&self) -> Result<ReleaseRemota, ErrorActualizacion>;
}

/// Hay una versión más nueva que la instalada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actualizacion {
    /// Versión instalada.
    pub instalada: Version,
    /// Última versión publicada, ya validada.
    pub ultima: Version,
    /// Notas en texto plano, sin caracteres de control y acotadas.
    pub notas: String,
}

impl Actualizacion {
    /// Bloque de comandos para instalar `ultima` según `instalacion`.
    pub fn bloque(&self, idioma: Idioma, instalacion: &Instalacion) -> String {
        bloque::generar(&self.ultima, idioma, instalacion)
    }
}

/// Resultado de la búsqueda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busqueda {
    /// No hay nada más nuevo (incluye prereleases y borradores, que se ignoran).
    AlDia {
        /// Versión instalada.
        instalada: Version,
    },
    /// Hay una versión nueva.
    Disponible(Actualizacion),
}

/// Busca actualizaciones frente a la versión compilada.
pub async fn buscar<C: ClienteReleases>(cliente: &C) -> Result<Busqueda, ErrorActualizacion> {
    buscar_desde(cliente, env!("CARGO_PKG_VERSION")).await
}

/// Como [`buscar`], con la versión instalada indicada (para pruebas).
pub async fn buscar_desde<C: ClienteReleases>(
    cliente: &C,
    instalada: &str,
) -> Result<Busqueda, ErrorActualizacion> {
    let instalada = Version::parsear(instalada).ok_or(ErrorActualizacion::DatosInvalidos)?;
    let release = cliente.ultima().await?;
    if release.draft || release.prerelease {
        return Ok(Busqueda::AlDia { instalada });
    }
    let ultima =
        Version::desde_etiqueta(&release.tag_name).ok_or(ErrorActualizacion::EtiquetaInvalida)?;
    if ultima <= instalada {
        return Ok(Busqueda::AlDia { instalada });
    }
    Ok(Busqueda::Disponible(Actualizacion {
        instalada,
        ultima,
        notas: limpiar_notas(release.body.as_deref().unwrap_or("")),
    }))
}

/// Caracteres de formato invisibles (bidi, ancho cero, guion blando) que harían que las notas
/// parecieran otro texto.
fn es_formato_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// Texto plano: sin retornos de carro ni caracteres de control (salvo salto y tabulador) ni de
/// formato invisibles, y acotado a [`MAX_NOTAS`] caracteres.
fn limpiar_notas(notas: &str) -> String {
    let mut limpio: String = notas
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !(c.is_control() || es_formato_invisible(*c)))
        .take(MAX_NOTAS + 1)
        .collect();
    if limpio.chars().count() > MAX_NOTAS {
        limpio = limpio.chars().take(MAX_NOTAS).collect();
        limpio.push('…');
    }
    limpio.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Doble(Result<ReleaseRemota, ErrorActualizacion>);

    impl ClienteReleases for Doble {
        async fn ultima(&self) -> Result<ReleaseRemota, ErrorActualizacion> {
            self.0.clone()
        }
    }

    fn release(tag: &str) -> ReleaseRemota {
        ReleaseRemota {
            tag_name: tag.into(),
            body: Some("Notas <b>x</b>".into()),
            prerelease: false,
            draft: false,
        }
    }

    async fn probar(r: ReleaseRemota) -> Result<Busqueda, ErrorActualizacion> {
        buscar_desde(&Doble(Ok(r)), "1.0.0").await
    }

    #[tokio::test]
    async fn sin_novedad() {
        for tag in ["v1.0.0", "v0.9.9"] {
            assert!(matches!(
                probar(release(tag)).await,
                Ok(Busqueda::AlDia { .. })
            ));
        }
    }

    #[tokio::test]
    async fn version_nueva() {
        let Ok(Busqueda::Disponible(a)) = probar(release("v1.10.0")).await else {
            panic!("debía haber novedad");
        };
        assert_eq!(a.ultima.to_string(), "1.10.0");
        assert_eq!(a.instalada.to_string(), "1.0.0");
        assert_eq!(a.notas, "Notas <b>x</b>");
        assert!(
            a.bloque(Idioma::Es, &Instalacion::Deb)
                .contains("gitmereba_1.10.0_amd64.deb")
        );
    }

    #[tokio::test]
    async fn etiquetas_maliciosas_no_producen_bloque() {
        for tag in [
            "v1.2.3; rm -rf ~",
            "v1.2.3\nrm -rf ~",
            "v1.2.3 rm",
            "v1.2.3$(id)",
            "v9.9.9`id`",
            "",
        ] {
            assert_eq!(
                probar(release(tag)).await,
                Err(ErrorActualizacion::EtiquetaInvalida),
                "{tag:?}"
            );
        }
    }

    #[tokio::test]
    async fn prerelease_y_borrador_se_ignoran() {
        let mut r = release("v2.0.0");
        r.prerelease = true;
        assert!(matches!(probar(r).await, Ok(Busqueda::AlDia { .. })));
        let mut r = release("v2.0.0");
        r.draft = true;
        assert!(matches!(probar(r).await, Ok(Busqueda::AlDia { .. })));
    }

    #[tokio::test]
    async fn error_de_red_se_propaga() {
        let e = ErrorActualizacion::Red("sin conexión".into());
        assert_eq!(buscar_desde(&Doble(Err(e.clone())), "1.0.0").await, Err(e));
    }

    #[test]
    fn json_malformado_o_con_tipos_malos() {
        assert!(serde_json::from_str::<ReleaseRemota>("{no").is_err());
        assert!(serde_json::from_str::<ReleaseRemota>(r#"{"tag_name":5}"#).is_err());
        assert!(serde_json::from_str::<ReleaseRemota>("{}").is_err());
    }

    #[test]
    fn las_notas_se_limpian_y_acotan() {
        assert_eq!(limpiar_notas("a\r\n\u{1b}[31mb\u{7}"), "a\n[31mb");
        assert_eq!(
            limpiar_notas("v\u{202E}1.0\u{200B}\u{2066}x\u{2069}\u{FEFF}\u{AD}ñ"),
            "v1.0xñ"
        );
        let largas = limpiar_notas(&"x".repeat(MAX_NOTAS * 2));
        assert_eq!(largas.chars().count(), MAX_NOTAS + 1);
        assert!(largas.ends_with('…'));
    }
}
