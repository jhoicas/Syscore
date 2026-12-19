-- =============================================================================
-- Syscore: contenido inicial (editable luego desde /admin)
--
-- Pendiente de confirmar con Syscore antes de publicar:
--   * address (vacio: no se inventa una direccion).
--   * Alcance real del soporte "alineado a ISO" (que norma).
--   * Si el CCTV incluye monitoreo y las condiciones de alquiler de equipos.
--   * Texto legal de data_policy_text: revisarlo con asesoria juridica.
-- =============================================================================

-- ---------------------------------------------------------------------------
-- site_settings (fila unica)
-- ---------------------------------------------------------------------------
insert into public.site_settings (
  id, company_name, whatsapp_number, whatsapp_default_message, address, email, city,
  social_links, hero_title, hero_subtitle, data_policy_text
) values (
  1,
  'SYSCORE S.A.S.',
  '573184705573',
  'Hola, quiero información sobre los servicios de Syscore.',
  '',
  'comercial@syscore.co',
  'Cali, Valle del Cauca, Colombia',
  '{}'::jsonb,
  'Lo que se instala. Lo que se programa.',
  'Software a medida, infraestructura TI y seguridad electrónica para empresas de Cali, Yumbo, Palmira y Jamundí.',
  $t$Autorizo a SYSCORE S.A.S. para tratar mis datos personales (nombre, correo electrónico, teléfono y mensaje) con la finalidad de responder mi solicitud y contactarme sobre sus servicios, conforme a la Ley 1581 de 2012. Puedo conocer, actualizar, rectificar o suprimir mis datos y revocar esta autorización escribiendo a comercial@syscore.co.$t$
)
on conflict (id) do nothing;

-- ---------------------------------------------------------------------------
-- services: el software a medida va primero y destacado
-- ---------------------------------------------------------------------------
insert into public.services
  (title, slug, summary, body, icon, is_featured, sort_order, is_active, seo_title, seo_description)
values
(
  'Desarrollo de software a medida',
  'desarrollo-de-software',
  'Sistemas de gestión, integraciones, portales y automatización construidos sobre las reglas de su empresa.',
  $t$Diseñamos y construimos software a la medida de su operación: sistemas de gestión y administración, integraciones con las aplicaciones que ya usa, portales y aplicaciones web para clientes y equipos, y automatización de procesos repetitivos.

Participamos desde el levantamiento de requisitos hasta la puesta en marcha y el soporte posterior, para que el sistema se adapte a la forma de trabajar de su empresa y no al revés.$t$,
  'code', true, 1, true,
  'Desarrollo de software a medida en Cali | SYSCORE S.A.S.',
  'Sistemas de gestión, integraciones, portales y automatización de procesos hechos a la medida de su empresa en Cali, Yumbo, Palmira y Jamundí.'
),
(
  'Soporte TI y mesa de ayuda alineados a ISO',
  'soporte-ti-mesa-de-ayuda',
  'Mesa de ayuda con procedimientos documentados, registro de casos y seguimiento.',
  $t$Atendemos los requerimientos de tecnología de su equipo con procedimientos documentados, registro de cada caso y seguimiento hasta el cierre, alineados a buenas prácticas de normas ISO.

La atención puede ser remota o en sitio, según el caso.$t$,
  'headset', false, 2, true,
  'Soporte TI y mesa de ayuda en Cali | SYSCORE S.A.S.',
  'Mesa de ayuda y soporte TI con procedimientos documentados y seguimiento de casos para empresas en Cali y el Valle del Cauca.'
),
(
  'Infraestructura TI y redes',
  'infraestructura-ti-redes',
  'Cableado estructurado, redes, servidores y racks pensados para crecer sin rehacerlos.',
  $t$Diseñamos, instalamos y mantenemos la infraestructura tecnológica de su empresa: cableado estructurado, redes cableadas e inalámbricas, servidores y racks.

Planeamos la instalación pensando en el crecimiento, para que ampliar su operación no implique rehacer lo ya instalado.$t$,
  'network', false, 3, true,
  'Infraestructura TI y redes en Cali | SYSCORE S.A.S.',
  'Cableado estructurado, redes, servidores y racks para empresas en Cali, la zona industrial de Yumbo, Palmira y Jamundí.'
),
(
  'Seguridad electrónica y CCTV',
  'seguridad-electronica-cctv',
  'Cámaras, control de acceso y alarmas, instalados y con mantenimiento.',
  $t$Instalamos y mantenemos sistemas de videovigilancia (CCTV), control de acceso y alarmas para oficinas, bodegas y plantas.

Evaluamos el sitio, definimos la ubicación de cada equipo y dejamos el sistema funcionando y documentado.$t$,
  'camera', false, 4, true,
  'Seguridad electrónica y CCTV en Cali | SYSCORE S.A.S.',
  'Cámaras de seguridad, control de acceso y alarmas instalados y con mantenimiento para empresas en Cali y el Valle del Cauca.'
),
(
  'Venta y alquiler de equipos',
  'equipos-empresariales',
  'Equipos empresariales para comprar o alquilar por el tiempo que los necesite.',
  $t$Suministramos equipos de cómputo y tecnología para empresas, en venta o en alquiler.

El alquiler es una opción para proyectos, eventos o temporadas en las que no conviene comprar. Las condiciones se acuerdan según cada caso.$t$,
  'laptop', false, 5, true,
  'Venta y alquiler de equipos empresariales en Cali | SYSCORE S.A.S.',
  'Venta y alquiler de equipos de cómputo y tecnología para empresas en Cali, Yumbo, Palmira y Jamundí.'
),
(
  'Licenciamiento Microsoft 365',
  'licenciamiento-microsoft-365',
  'Licencias, correo, Teams y almacenamiento configurados y administrados para su equipo.',
  $t$Le ayudamos a elegir, adquirir y administrar las licencias de Microsoft 365 que su empresa necesita: correo corporativo, Teams, almacenamiento en la nube y aplicaciones de Office.

Configuramos los usuarios y accesos para que su equipo empiece a trabajar sin interrupciones.$t$,
  'key', false, 6, true,
  'Licenciamiento Microsoft 365 en Cali | SYSCORE S.A.S.',
  'Licencias, correo corporativo, Teams y almacenamiento de Microsoft 365 configurados y administrados para su empresa en Cali.'
)
on conflict (slug) do nothing;

-- ---------------------------------------------------------------------------
-- page_sections: un bloque por acto del prototipo scroll-craft aprobado
--   (scrollcraft-work/builds/syscore-home). cta_url NULL = enlace de WhatsApp
--   armado por el backend desde site_settings. Las listas van una por linea.
-- ---------------------------------------------------------------------------
insert into public.page_sections
  (section_key, title, subtitle, body, cta_label, cta_url, sort_order, is_active)
values
-- Acto 1: portada (dos titulares 50/50)
(
  'hero',
  'Lo que se instala. Lo que se programa.',
  'Redes, cámaras y equipos para empresas de Cali, Yumbo, Palmira y Jamundí.',
  'Software a medida, soporte TI alineado a ISO y licenciamiento Microsoft 365.',
  'Escribir por WhatsApp', null, 1, true
),
-- Acto 2: servicios, columna izquierda (los items salen de la tabla services)
(
  'servicios_sitio',
  'Lo que se instala y se mantiene.',
  'En sitio',
  '', 'Escribir por WhatsApp', null, 2, true
),
-- Acto 2: servicios, columna derecha
(
  'servicios_codigo',
  'Lo que se configura y se programa.',
  'En código',
  'La pieza que no viene en ninguna caja. Más abajo.',
  'Escribir por WhatsApp', null, 3, true
),
-- Acto 3: cobertura (titulo y subtitulo son los dos encabezados; body una zona por linea)
(
  'cobertura',
  'Cali, barrio por barrio.',
  'Y el corredor industrial.',
  E'Cali: Granada, El Peñón, San Fernando, Ciudad Jardín\nYumbo: Zona Industrial\nPalmira\nJamundí',
  null, null, 4, true
),
-- Acto 4: silencio previo al pico (titulo = lado izquierdo, subtitulo = lado derecho)
(
  'silencio',
  'Un rack bien armado no conoce su negocio.',
  'Su forma de trabajar no viene en ninguna caja.',
  '', null, null, 5, true
),
-- Acto 5, primera mitad: la frase que el divisor traduce (titulo = texto, subtitulo = version en codigo)
(
  'pico_frase',
  'Redes, cámaras y equipos funcionando.',
  'empresa.operar(redes, camaras, equipos);',
  '', null, null, 6, true
),
-- Acto 5, resolucion y cierre
(
  'software_pico',
  'Desarrollo de software a medida.',
  'Sistemas construidos sobre las reglas de su empresa, no al revés.',
  E'Sistemas de gestión y administración propios\nIntegración con las aplicaciones que ya usa\nPortales y aplicaciones web para clientes y equipos\nAutomatización de procesos repetitivos',
  'Escribir por WhatsApp', null, 7, true
)
on conflict (section_key) do nothing;
