# Datos geoespaciales vendored

## `macrosectores.geojson`

- **Fuente**: IDE Temuco, servicio público de ArcGIS «Servicio de
  Macrosectores»
  (`https://services5.arcgis.com/eRZzgPfrzSdIBqJq/arcgis/rest/services/Servicio_de_Macrosectores/FeatureServer`)
- **Descarga**: 2026-11-22, vía la API REST del FeatureServer con
  `where=1=1&outFields=*&returnGeometry=true&outSR=4326&f=geojson`
  (coordenadas GPS WGS84, formato GeoJSON).
- **Contenido verificado**: 10 polígonos (`Polygon`, sin hoyos), campo
  `macrosect` con los 10 nombres oficiales, `area_km2`, `num_uveci` y datos
  del censo 2017 (`pob_total`, `tot_hombre`, `tot_mujere`, tramos de edad,
  `tot_viv_pa`). Rango: lon −72.825…−72.51, lat −38.782…−38.679.
  `ultima_act` del dataset: JUNIO 2019.
- **Licencia**: consulta y descarga públicas permitidas, edición prohibida,
  atribución obligatoria («IDE Temuco / Municipalidad de Temuco»). Solo
  lectura: el backend nunca escribe en el servicio de origen.
- **Actualización**: reemplazar este archivo por una descarga nueva del mismo
  endpoint y redesplegar (el binario lo incluye con `include_str!`).
