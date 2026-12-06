//! Versión `MAYOR.MENOR.PARCHE` y validación estricta de la etiqueta `vN.N.N`.

use std::fmt;

/// Máximo de dígitos por componente: evita desbordes y números absurdos.
const MAX_DIGITOS: usize = 6;

/// Versión semántica sin prerelease ni metadatos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    mayor: u32,
    menor: u32,
    parche: u32,
}

impl Version {
    /// Interpreta `N.N.N` (sin `v`). Solo dígitos ASCII, sin ceros a la izquierda
    /// (salvo el propio `0`) y como mucho seis dígitos por componente.
    pub fn parsear(texto: &str) -> Option<Self> {
        let mut partes = texto.split('.');
        let mayor = componente(partes.next()?)?;
        let menor = componente(partes.next()?)?;
        let parche = componente(partes.next()?)?;
        if partes.next().is_some() {
            return None;
        }
        Some(Self {
            mayor,
            menor,
            parche,
        })
    }

    /// Interpreta una etiqueta `vN.N.N`. Cualquier otra cosa (espacios, saltos de línea,
    /// sufijos, mayúsculas) se rechaza.
    pub fn desde_etiqueta(etiqueta: &str) -> Option<Self> {
        Self::parsear(etiqueta.strip_prefix('v')?)
    }
}

fn componente(texto: &str) -> Option<u32> {
    if texto.is_empty() || texto.len() > MAX_DIGITOS {
        return None;
    }
    if !texto.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if texto.len() > 1 && texto.starts_with('0') {
        return None;
    }
    texto.parse().ok()
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.mayor, self.menor, self.parche)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_etiquetas_validas() {
        let v = Version::desde_etiqueta("v1.12.0").expect("válida");
        assert_eq!(v.to_string(), "1.12.0");
        assert!(Version::desde_etiqueta("v0.0.0").is_some());
    }

    #[test]
    fn rechaza_etiquetas_raras() {
        for e in [
            "",
            "v",
            "1.2.3",
            "V1.2.3",
            "v1.2",
            "v1.2.3.4",
            "v1.2.3\n",
            "v1.2.3 ",
            " v1.2.3",
            "v1.2.3; rm -rf ~",
            "v1.2.3\nrm -rf ~",
            "v1.2.3-rc1",
            "v1.2.3+meta",
            "v01.2.3",
            "v1.02.3",
            "v1.2.-3",
            "v1.2.+3",
            "v1..3",
            "v1.2.1234567",
            "v1.2.٣",
            "v1.2.99999999999999999999",
        ] {
            assert!(Version::desde_etiqueta(e).is_none(), "debía rechazar {e:?}");
        }
    }

    #[test]
    fn compara_numericamente() {
        let a = Version::parsear("0.9.0").expect("válida");
        let b = Version::parsear("0.10.0").expect("válida");
        assert!(b > a);
        assert!(Version::parsear("1.0.0") > Version::parsear("0.99.99"));
    }
}
