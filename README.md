# Innova · API de gestión de ayudas y emergencias

Backend en Rust con [Cot](https://cot.rs) y SQLite. Esta primera entrega
implementa registro, inicio de sesión y autorización por roles mediante tokens
Bearer. El módulo de casos y ayudas se construirá sobre esta base.

## Requisitos

- Rust 1.88 o superior
- SQLite (integrado mediante `sqlx`)

## Puesta en marcha

```bash
cargo run
```

La primera ejecución crea `db.sqlite3`, aplica las migraciones y crea una cuenta
administradora:

| Usuario | Contraseña  | Rol           |
|---------|-------------|---------------|
| `admin` | `admin1234` | Administrador |

Para personalizar la cuenta inicial, define las variables antes del primer
arranque:

```bash
ADMIN_USERNAME=mi.usuario \
ADMIN_PASSWORD='una-contraseña-larga' \
ADMIN_DISPLAY_NAME='Nombre Apellido' \
cargo run
```

La API queda disponible en `http://127.0.0.1:8000`.

> La cuenta inicial solo se crea si el usuario no existe. Cambiar
> `ADMIN_PASSWORD` después de la primera ejecución **no** cambia la contraseña
> existente.

## Autenticación

El registro y el login devuelven un token opaco de 256 bits:

```json
{
  "token": "8f3c...",
  "token_type": "Bearer",
  "user": {
    "id": 2,
    "username": "jperez",
    "display_name": "Juan Pérez",
    "role": "user",
    "is_admin": false,
    "active": true
  }
}
```

En las siguientes peticiones envía el token en el encabezado:

```http
Authorization: Bearer 8f3c...
```

Solo se almacena el hash BLAKE3 del token en la base de datos. `POST
/api/auth/logout` revoca únicamente el token utilizado en esa petición.

## Roles

- **Administrador** (`admin`): consulta cuentas y estadísticas, cambia roles y
  activa/desactiva cuentas.
- **Usuario** (`user`): se registra, inicia sesión y consulta su propia cuenta.
  Todavía no tiene módulos de negocio asignados.

Reglas incluidas:

- El registro público siempre crea cuentas con rol `user`.
- Nadie puede cambiarse el rol ni desactivar su propia cuenta.
- Una cuenta desactivada no puede iniciar sesión y sus tokens dejan de ser
  aceptados de inmediato.
- Las contraseñas se almacenan con el hash de Cot (`password-auth`/Argon2).

## Endpoints

| Método | Ruta | Acceso | Descripción |
|--------|------|--------|-------------|
| GET | `/` | Público | Información del servicio |
| GET | `/api/health` | Público | Estado del servicio |
| POST | `/api/auth/register` | Público | Crear cuenta y emitir token |
| POST | `/api/auth/login` | Público | Iniciar sesión y emitir token |
| POST | `/api/auth/logout` | Autenticado | Revocar el token actual |
| GET | `/api/me` | Autenticado | Datos de la cuenta actual |
| GET | `/api/admin/users` | Administrador | Listar cuentas |
| GET | `/api/admin/stats` | Administrador | Totales por rol y estado |
| PATCH | `/api/admin/users/{id}/role` | Administrador | Cambiar rol |
| PATCH | `/api/admin/users/{id}/status` | Administrador | Activar/desactivar cuenta |
| POST | `/api/admin/emergencies` | Administrador | Crear emergencia |
| GET | `/api/admin/emergencies` | Administrador | Listar emergencias |
| PATCH | `/api/admin/emergencies/{id}` | Administrador | Editar emergencia |
| PATCH | `/api/admin/emergencies/{id}/state` | Administrador | Cambiar estado |
| POST | `/api/admin/emergencies/{id}/deliveries` | Administrador | Registrar entrega de bienes |
| GET | `/api/emergencies/lookup?code=...` | Público | Consultar emergencia por código |
| POST | `/api/admin/stock/items` | Administrador | Crear insumo |
| GET | `/api/admin/stock/items` | Administrador | Listar insumos |
| PATCH | `/api/admin/stock/items/{id}` | Administrador | Editar o retirar insumo |
| POST | `/api/admin/stock/movements` | Administrador | Registrar movimiento |
| GET | `/api/geo/macrosectores` | Público | GeoJSON de macrosectores |
| GET | `/api/macrosectores` | Público | Listar macrosectores |
| GET | `/api/macrosectores/locate?lat=..&lng=..` | Público | Localizar macrosector por GPS |

En las rutas de administración, `{id}` es el `id` de la cuenta devuelto por el
registro, el login o el listado de usuarios.

La referencia completa de rutas, cuerpos y códigos de respuesta está en
[`docs/routes.md`](docs/routes.md).

### Ejemplos

Registro:

```bash
curl -X POST http://127.0.0.1:8000/api/auth/register \
  -H 'Content-Type: application/json' \
  -d '{
    "username": "jperez",
    "display_name": "Juan Pérez",
    "password": "una-clave-segura"
  }'
```

Login:

```bash
curl -X POST http://127.0.0.1:8000/api/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username": "admin", "password": "admin1234"}'
```

Consultar la cuenta actual:

```bash
curl http://127.0.0.1:8000/api/me \
  -H 'Authorization: Bearer <token>'
```

Cambiar el rol de una cuenta (solo administrador):

```bash
curl -X PATCH http://127.0.0.1:8000/api/admin/users/2/role \
  -H 'Authorization: Bearer <token-admin>' \
  -H 'Content-Type: application/json' \
  -d '{"role": "admin"}'
```

Desactivar una cuenta (solo administrador):

```bash
curl -X PATCH http://127.0.0.1:8000/api/admin/users/2/status \
  -H 'Authorization: Bearer <token-admin>' \
  -H 'Content-Type: application/json' \
  -d '{"active": false}'
```

Crear una emergencia (solo administrador; el macrosector se deriva solo):

```bash
curl -X POST http://127.0.0.1:8000/api/admin/emergencies \
  -H 'Authorization: Bearer <token-admin>' \
  -H 'Content-Type: application/json' \
  -d '{
    "category": "incendio",
    "help_type": "alimentos",
    "title": "Incendio calle Prat",
    "address": "Prat 123, Temuco",
    "latitude": -38.7359,
    "longitude": -72.5904
  }'
# → "macrosector": "centro"
```

Consultar una emergencia por código (sin login):

```bash
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-X7K2-Q9P4'
```

Listar macrosectores y localizar un punto (sin login):

```bash
curl http://127.0.0.1:8000/api/macrosectores | jq '.macrosectores | length'
curl 'http://127.0.0.1:8000/api/macrosectores/locate?lat=-38.7397&lng=-72.5901'
```

Datos territoriales: `public/data/macrosectores.geojson` (IDE Temuco /
Municipalidad de Temuco, datos abiertos con atribución obligatoria).

### CORS

El backend permite peticiones desde orígenes de desarrollo local por defecto
(`localhost`/`127.0.0.1` en los puertos 3000, 4200, 5173 y 8080). Para otros
orígenes, define `CORS_ALLOWED_ORIGINS` con una lista separada por comas:

```bash
CORS_ALLOWED_ORIGINS='https://app.municipalidad.cl,http://localhost:5173' cargo run
```

La autenticación por `Authorization: Bearer` y los cuerpos JSON disparan
preflight, por lo que el layer responde `OPTIONS` y permite esos encabezados.

Crear un insumo (solo administrador):

```bash
curl -X POST http://127.0.0.1:8000/api/admin/stock/items \
  -H 'Authorization: Bearer <token-admin>' \
  -H 'Content-Type: application/json' \
  -d '{
    "name": "Colchoneta 1 plaza",
    "unit": "unidad",
    "category": "abrigo",
    "quantity": 50,
    "threshold": 10
  }'
```

Registrar una entrega (solo administrador; descuenta stock sin mover el estado):

```bash
curl -X POST http://127.0.0.1:8000/api/admin/emergencies/1/deliveries \
  -H 'Authorization: Bearer <token-admin>' \
  -H 'Content-Type: application/json' \
  -d '{"lines": [{"item_id": 1, "quantity": 4}]}'
```

### Datos de demostración

Con una base de datos nueva, arranca con la variable activada para cargar un
juego de datos de ejemplo: 5 insumos de bodega y 27 emergencias repartidas por
los 10 macrosectores oficiales, que cubren los seis tipos de ayuda
(`alimentos`, `higiene`, `abrigo`, `dinero`, `materiales`, `otro`) y los tres
estados, con entregas de bienes, ayuda monetaria y macrosectores derivados de
las coordenadas. Los timestamps se reparten en varios meses para que los
indicadores tengan series y mapa de frecuencia. El primer arranque sin la
variable no crea nada y los siguientes la ignoran:

```bash
rm -f db.sqlite3* && INNOVA_SEED_DEMO=1 cargo run
```

Los datos de la demo incluyen un bloque de 8 casos en Pedro de Valdivia y al
menos uno por cada macrosector. Los tres casos `dinero` tienen ayuda monetaria
registrada (180.000, 250.000 y 120.000 CLP). Con una sesión de administrador,
el dashboard agregado se consulta en:

```bash
curl 'http://127.0.0.1:8000/api/admin/dashboard?months=12' \
  -H "Authorization: Bearer <token-admin>"
```

Códigos públicos de la demo (sin login):

```bash
# Casos base
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-AB12'  # abrigo, centro, entregada
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-CD34'  # alimentos, amanecer, en proceso
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-EF56'  # abrigo, sin macrosector
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-GH78'  # higiene, el carmen
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-JK90'  # materiales, poniente
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-MN23'  # dinero, pueblo nuevo (sin stock)
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-DEM0-PQ45'  # otro, botrolhue

# Pedro de Valdivia
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-PDV1-AA11'  # abrigo, entregada
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-PDV1-EE15'  # dinero, en proceso
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-PDV1-FF16'  # abrigo, recibida

# Resto de macrosectores
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-BRZ1-AA21'  # labranza
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-CST1-CC23'  # costanera del cautín
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-NEL1-EE25'  # ñielol
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-AMN1-GG27'  # amanecer
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-CNT1-JJ29'  # centro
curl 'http://127.0.0.1:8000/api/emergencies/lookup?code=TMO-PNT1-MM31'  # poniente
```

### Errores

Los errores se devuelven como JSON con el código HTTP correspondiente:

```json
{ "error": "El nombre de usuario ya está en uso." }
```

Códigos usados: `400` validación, `401` token ausente o inválido, `403` rol
insuficiente o cuenta desactivada, `404` cuenta inexistente, `409` usuario
duplicado, `500` error interno.

## Estructura

```
config/
  dev.toml             # SQLite para desarrollo
  prod.toml.example    # plantilla para producción
src/
  main.rs              # proyecto Cot, rutas, error handler y admin inicial
  api.rs               # token Bearer, guardas de rol y errores JSON
  auth.rs              # registro, login, logout y /api/me
  admin.rs             # endpoints de administración de cuentas
  emergencies.rs       # emergencias: códigos, validación y endpoints
  models.rs            # UserProfile, ApiToken, Emergency y enums
  tests.rs             # pruebas unitarias e integración HTTP
  migrations/          # esquema de base de datos
```

`UserProfile` guarda los datos de aplicación (rol, nombre visible, estado) y se
vincula por `user_id` con `DatabaseUser`, el usuario de autenticación que provee
Cot. `ApiToken` guarda únicamente el hash del token emitido.

## Calidad y verificación

El proyecto exige estas comprobaciones antes de integrar cambios:

```bash
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

La configuración de Clippy (`Cargo.toml`) deniega los grupos `pedantic` y
`nursery`, además de `unwrap_used`, `expect_used`, `indexing_slicing`,
`arithmetic_side_effects`, `panic`, `todo`, `unimplemented`, `unreachable`,
`exit`, `as_conversions`, `string_slice`, `panic_in_result_fn` y
`unchecked_time_subtraction`. Cualquier excepción debe ser un `allow` local y
justificado; no se aceptan excepciones globales para código escrito a mano.

Los helpers síncronos puros que procesan entrada no confiable —parseo del valor
Bearer, conversión de roles y validaciones de registro— usan `#[no_panic]` para
que el enlazador falle si el compilador no puede demostrar que no entran en
pánico. Limitaciones importantes:

- `#[no_panic]` no admite funciones `async`, por lo que los handlers HTTP se
  cubren con Clippy y las pruebas de integración, no con el atributo.
- `hash_token` no se anota: BLAKE3 y la asignación de `String` conservan rutas de
  pánico que el enlazador no puede demostrar. Se cubre con lint y pruebas.
- La detección ocurre al enlazar: `cargo check` y `cargo clippy` no la
  ejercitan. Hay que ejecutar `cargo build` o `cargo build --release`.
- El perfil de desarrollo usa `opt-level = 1` y el de release `lto = "fat"` con
  `codegen-units = 1` para que el enlazador pueda demostrar la ausencia de
  pánicos. Las anotaciones se activan solo en builds de release, de modo que
  `cargo run` y `cargo test` enlazan con normalidad.

## Producción

1. Copia `config/prod.toml.example` a `config/prod.toml`.
2. Configura la URL de la base de datos.
3. Define `ADMIN_USERNAME` y `ADMIN_PASSWORD` con credenciales fuertes.
4. Ejecuta con `cargo run --release` o `cargo run -- -c config/prod.toml`.

## Pendiente para siguientes iteraciones

- Expiración y rotación de tokens, además de refresh tokens.
- CORS si el frontend se sirve desde otro origen.
- Rate limiting en login y registro.
- Recuperación y cambio de contraseña.
- Módulo de recepción y evaluación de casos (necesidad manifiesta).
- Registro de ayudas, actas de entrega e informes sociales.
- Catálogo servido de macrosectores (listo); pendiente: reportes agregados por macrosector y mapeo de comunidades rurales.
- Auditoría de acciones administrativas.
