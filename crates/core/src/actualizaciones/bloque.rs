//! Generador del bloque de comandos que el usuario pega en su terminal.
//!
//! Solo recibe una [`Version`] ya validada (dígitos y puntos), de modo que ningún texto
//! procedente de la red llega al bloque. La única pieza local es la ruta del AppImage, que
//! sale del propio proceso y va siempre entre comillas simples escapadas.

use std::path::Path;

use crate::idioma::Idioma;

use super::version::Version;

const BASE: &str = "https://github.com/me-re-ba/gitmereba/releases/download";

/// Cómo está instalado gitmereba: decide qué paquete descarga el bloque y cómo lo instala.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instalacion {
    /// Paquete `.deb` (o cualquier instalación que no sea un AppImage).
    Deb,
    /// AppImage: la ruta, ya entrecomillada para la shell, del fichero que hay que sustituir
    /// (los temporizadores de las cuentas apuntan a ella).
    AppImage(String),
}

impl Instalacion {
    /// Instalación del proceso actual: AppImage si `APPIMAGE` es válida; si no, `.deb`.
    pub fn del_proceso() -> Self {
        crate::entorno::ruta_appimage()
            .and_then(|ruta| Self::appimage(&ruta))
            .unwrap_or(Self::Deb)
    }

    /// AppImage en `ruta`. `None` si la ruta no es absoluta, no es UTF-8 o lleva
    /// caracteres de control.
    pub fn appimage(ruta: &Path) -> Option<Self> {
        let texto = ruta.to_str()?;
        if !ruta.is_absolute() || texto.chars().any(char::is_control) {
            return None;
        }
        Some(Self::AppImage(entrecomillar(texto)))
    }
}

/// Comillas simples de shell: dentro no se interpreta nada salvo `'`, que se escribe `'\\''`.
fn entrecomillar(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', "'\\''"))
}

/// Bloque de comandos para descargar, comprobar e instalar `version`.
pub fn generar(version: &Version, idioma: Idioma, instalacion: &Instalacion) -> String {
    let v = version.to_string();
    let url = format!("{BASE}/v{v}");
    let (cierra, opcional) = match idioma {
        Idioma::Es => (
            "# Cierra la ventana de gitmereba antes de instalar.",
            "# Opcional (requiere gh): comprueba la procedencia del paquete.",
        ),
        Idioma::En => (
            "# Close the gitmereba window before installing.",
            "# Optional (requires gh): check the package provenance.",
        ),
    };
    let (paquete, instalar, comprobar) = match instalacion {
        Instalacion::Deb => {
            let deb = format!("gitmereba_{v}_amd64.deb");
            let instalar = format!("sudo apt install ./{deb}");
            (deb, instalar, "gitmereba --version".to_string())
        }
        Instalacion::AppImage(destino) => {
            let imagen = format!("gitmereba_{v}_x86_64.AppImage");
            let instalar = format!("install -m 0755 {imagen} {destino}");
            (imagen, instalar, format!("{destino} --version"))
        }
    };
    format!(
        "{cierra}
(
  set -euo pipefail
  dir=\"$(mktemp -d)\"
  trap 'rm -rf \"$dir\"' EXIT
  cd \"$dir\"
  curl -fsSLO {url}/{paquete}
  curl -fsSLO {url}/SHA256SUMS
  sha256sum --ignore-missing -c SHA256SUMS
  {opcional}
  # gh attestation verify {paquete} --repo me-re-ba/gitmereba
  {instalar}
  {comprobar}
)
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contiene_los_pasos_con_la_version() {
        let v = Version::parsear("1.2.3").expect("válida");
        let b = generar(&v, Idioma::Es, &Instalacion::Deb);
        for t in [
            "set -euo pipefail",
            "mktemp -d",
            "trap 'rm -rf \"$dir\"' EXIT",
            "curl -fsSLO https://github.com/me-re-ba/gitmereba/releases/download/v1.2.3/gitmereba_1.2.3_amd64.deb",
            "curl -fsSLO https://github.com/me-re-ba/gitmereba/releases/download/v1.2.3/SHA256SUMS",
            "sha256sum --ignore-missing -c SHA256SUMS",
            "sudo apt install ./gitmereba_1.2.3_amd64.deb",
            "gitmereba --version",
            "# gh attestation verify gitmereba_1.2.3_amd64.deb --repo me-re-ba/gitmereba",
            "Cierra la ventana",
        ] {
            assert!(b.contains(t), "falta {t:?} en:\n{b}");
        }
        assert!(generar(&v, Idioma::En, &Instalacion::Deb).contains("Close the gitmereba window"));
    }

    #[test]
    fn solo_aparecen_urls_fijas_y_la_version() {
        let v = Version::parsear("10.0.7").expect("válida");
        let b = generar(&v, Idioma::En, &Instalacion::Deb);
        for linea in b.lines().filter(|l| l.contains("http")) {
            assert!(
                linea.contains("https://github.com/me-re-ba/gitmereba/releases/download/v10.0.7/"),
                "{linea}"
            );
        }
        assert!(!b.contains(';'), "sin separadores de comandos: {b}");
    }

    #[test]
    fn appimage_descarga_el_appimage_y_sustituye_el_fichero_sin_sudo() {
        let v = Version::parsear("1.2.3").expect("válida");
        let inst = Instalacion::appimage(Path::new("/home/ana/Apps/gitmereba.AppImage"))
            .expect("ruta válida");
        let b = generar(&v, Idioma::Es, &inst);
        for t in [
            "curl -fsSLO https://github.com/me-re-ba/gitmereba/releases/download/v1.2.3/gitmereba_1.2.3_x86_64.AppImage",
            "curl -fsSLO https://github.com/me-re-ba/gitmereba/releases/download/v1.2.3/SHA256SUMS",
            "sha256sum --ignore-missing -c SHA256SUMS",
            "install -m 0755 gitmereba_1.2.3_x86_64.AppImage '/home/ana/Apps/gitmereba.AppImage'",
            "'/home/ana/Apps/gitmereba.AppImage' --version",
        ] {
            assert!(b.contains(t), "falta {t:?} en:\n{b}");
        }
        assert!(!b.contains("sudo"), "{b}");
        assert!(!b.contains(".deb"), "{b}");
    }

    #[test]
    fn appimage_rechaza_rutas_relativas_o_con_control() {
        for ruta in [
            "gitmereba.AppImage",
            "/tmp/a\nrm -rf ~",
            "/tmp/a\u{1b}b",
            "/tmp/a\rb",
        ] {
            assert_eq!(Instalacion::appimage(Path::new(ruta)), None, "{ruta:?}");
        }
    }

    #[test]
    fn la_ruta_del_appimage_llega_literal_a_la_shell() {
        let ruta = "/home/a b/it's;$(id)`id`\"$HOME\\.AppImage";
        let Some(Instalacion::AppImage(entrecomillada)) = Instalacion::appimage(Path::new(ruta))
        else {
            panic!("debía aceptarse");
        };
        let salida = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("printf '%s' {entrecomillada}"))
            .output()
            .expect("sh");
        assert!(salida.status.success());
        assert_eq!(String::from_utf8_lossy(&salida.stdout), ruta);
    }
}
