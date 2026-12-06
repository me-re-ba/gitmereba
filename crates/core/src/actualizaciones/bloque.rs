//! Generador del bloque de comandos que el usuario pega en su terminal.
//!
//! Solo recibe una [`Version`] ya validada (dígitos y puntos), de modo que ningún texto
//! procedente de la red llega al bloque.

use crate::idioma::Idioma;

use super::version::Version;

const BASE: &str = "https://github.com/me-re-ba/gitmereba/releases/download";

/// Bloque de comandos para descargar, comprobar e instalar `version`.
pub fn generar(version: &Version, idioma: Idioma) -> String {
    let v = version.to_string();
    let deb = format!("gitmereba_{v}_amd64.deb");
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
    format!(
        "{cierra}
(
  set -euo pipefail
  dir=\"$(mktemp -d)\"
  trap 'rm -rf \"$dir\"' EXIT
  cd \"$dir\"
  curl -fsSLO {url}/{deb}
  curl -fsSLO {url}/SHA256SUMS
  sha256sum --ignore-missing -c SHA256SUMS
  {opcional}
  # gh attestation verify {deb} --repo me-re-ba/gitmereba
  sudo apt install ./{deb}
  gitmereba --version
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
        let b = generar(&v, Idioma::Es);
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
        assert!(generar(&v, Idioma::En).contains("Close the gitmereba window"));
    }

    #[test]
    fn solo_aparecen_urls_fijas_y_la_version() {
        let v = Version::parsear("10.0.7").expect("válida");
        let b = generar(&v, Idioma::En);
        for linea in b.lines().filter(|l| l.contains("http")) {
            assert!(
                linea.contains("https://github.com/me-re-ba/gitmereba/releases/download/v10.0.7/"),
                "{linea}"
            );
        }
        assert!(!b.contains(';'), "sin separadores de comandos: {b}");
    }
}
