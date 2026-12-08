//! `gitmereba actualizar`: consulta la última release y muestra el bloque de comandos para
//! instalarla. No descarga ni instala nada: toda la lógica vive en `gitmereba_core`.

use gitmereba_core::actualizaciones::{
    self, Busqueda, ClienteGithubReleases, ClienteReleases, Instalacion,
};
use gitmereba_core::idioma::{Idioma, Localizable};

use crate::salida;
use crate::textos_cli::TextoCli;

/// Líneas de salida del resultado de una búsqueda.
fn lineas(busqueda: &Busqueda, idioma: Idioma, instalacion: &Instalacion) -> Vec<String> {
    match busqueda {
        Busqueda::AlDia { instalada } => vec![
            TextoCli::ActInstalada(instalada.to_string()).texto(idioma),
            TextoCli::ActAlDia.texto(idioma),
        ],
        Busqueda::Disponible(actualizacion) => {
            let mut salida = vec![
                TextoCli::ActInstalada(actualizacion.instalada.to_string()).texto(idioma),
                TextoCli::ActUltima(actualizacion.ultima.to_string()).texto(idioma),
            ];
            if !actualizacion.notas.is_empty() {
                salida.push(String::new());
                salida.push(TextoCli::ActNotas.texto(idioma));
                salida.push(actualizacion.notas.clone());
            }
            salida.push(String::new());
            salida.push(TextoCli::ActComandos.texto(idioma));
            salida.push(String::new());
            salida.push(
                actualizacion
                    .bloque(idioma, instalacion)
                    .trim_end()
                    .to_string(),
            );
            salida
        }
    }
}

async fn ejecutar_con<C: ClienteReleases>(cliente: &C, idioma: Idioma) -> u8 {
    match actualizaciones::buscar(cliente).await {
        Ok(busqueda) => {
            let mut stdout = std::io::stdout().lock();
            for linea in lineas(&busqueda, idioma, &Instalacion::del_proceso()) {
                salida::linea(&mut stdout, &linea);
            }
            0
        }
        Err(error) => {
            let mut stderr = std::io::stderr().lock();
            let mensaje = TextoCli::ActError(error.localizar(idioma)).texto(idioma);
            salida::linea(&mut stderr, &format!("error: {mensaje}"));
            1
        }
    }
}

pub async fn ejecutar(idioma: Idioma) -> u8 {
    match ClienteGithubReleases::nuevo() {
        Ok(cliente) => ejecutar_con(&cliente, idioma).await,
        Err(error) => {
            let mut stderr = std::io::stderr().lock();
            let mensaje = TextoCli::ActError(error.localizar(idioma)).texto(idioma);
            salida::linea(&mut stderr, &format!("error: {mensaje}"));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmereba_core::actualizaciones::{ErrorActualizacion, ReleaseRemota};

    struct Doble(Result<ReleaseRemota, ErrorActualizacion>);

    impl ClienteReleases for Doble {
        async fn ultima(&self) -> Result<ReleaseRemota, ErrorActualizacion> {
            self.0.clone()
        }
    }

    fn release(tag: &str) -> ReleaseRemota {
        ReleaseRemota {
            tag_name: tag.to_string(),
            body: Some("Cambios".to_string()),
            prerelease: false,
            draft: false,
        }
    }

    #[tokio::test]
    async fn con_novedad_muestra_versiones_notas_y_bloque() {
        let busqueda = actualizaciones::buscar_desde(&Doble(Ok(release("v9.9.9"))), "0.1.0")
            .await
            .expect("búsqueda");
        let texto = lineas(&busqueda, Idioma::Es, &Instalacion::Deb).join("\n");
        assert!(texto.contains("Versión instalada: 0.1.0"));
        assert!(texto.contains("Última versión: 9.9.9"));
        assert!(texto.contains("Cambios"));
        assert!(texto.contains("sudo apt install ./gitmereba_9.9.9_amd64.deb"));
    }

    #[tokio::test]
    async fn al_dia_no_muestra_comandos() {
        let busqueda = actualizaciones::buscar_desde(&Doble(Ok(release("v0.1.0"))), "0.1.0")
            .await
            .expect("búsqueda");
        let texto = lineas(&busqueda, Idioma::En, &Instalacion::Deb).join("\n");
        assert!(texto.contains("You already have the latest version."));
        assert!(!texto.contains("apt install"));
    }

    #[tokio::test]
    async fn un_fallo_de_red_sale_con_error() {
        let doble = Doble(Err(ErrorActualizacion::Red("sin red".to_string())));
        assert_eq!(ejecutar_con(&doble, Idioma::Es).await, 1);
    }
}
