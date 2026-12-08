// Cambio de idioma de la ventana: botón EN/ES de la barra y selector de Ajustes.
//
// Cambiar el idioma guarda la preferencia y recarga la ventana, así que antes se pregunta
// a la vista activa si tiene cambios sin guardar (Ajustes registra su comprobación).

import { api } from './api.js';
import { avisar } from './dom.js';
import { idioma, t } from './i18n.js';

let hayCambiosSinGuardar = () => false;

/** Fija la comprobación de cambios sin guardar de la vista activa. `fn` devuelve un booleano. */
export function registrarCambiosSinGuardar(fn) {
  hayCambiosSinGuardar = fn;
}

/**
 * Guarda `codigo` (`'es'` | `'en'`) como preferencia y recarga la ventana. Devuelve
 * `false` si no se cambió (cambios sin guardar o error, ya avisados).
 */
export async function cambiarIdioma(codigo) {
  if (hayCambiosSinGuardar()) {
    // Recargar descartaría lo editado: se deja el idioma como estaba.
    avisar(t('ajustes.idioma.cambios_sin_guardar'), 'error');
    return false;
  }
  try {
    await api.fijarIdioma(codigo);
  } catch (error) {
    avisar(t('ajustes.idioma.error', { mensaje: error?.mensaje ?? error }), 'error');
    return false;
  }
  globalThis.location.reload();
  return true;
}

/** Botón de la barra que alterna entre inglés y español; muestra el idioma de destino. */
export function crearConmutadorIdioma() {
  const destino = idioma() === 'es' ? 'en' : 'es';
  const boton = document.createElement('button');
  boton.type = 'button';
  boton.className = 'btn ghost sm';
  boton.lang = destino;
  boton.textContent = t('idioma.boton.texto');
  boton.title = t('idioma.boton.titulo');
  boton.setAttribute('aria-label', t('idioma.boton.titulo'));
  boton.addEventListener('click', () => cambiarIdioma(destino));
  return boton;
}
