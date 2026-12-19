# Estela de Ceniza — Motor Open-World (Engine MVP)

Motor espacial y planetario en **Rust + `wgpu` (Vulkan / DX12) + `winit` + `egui`**, diseñado específicamente para aprovechar al máximo tu **Windows 11 con NVIDIA GeForce RTX 3060 Mobile**, con arquitectura limpia lista para portarse a **Android (Vulkan)** en el futuro.

> **Estado actual:** Sandbox técnico **sin historia ni diálogos**. Mundo abierto continuo, 5 naves detalladas intercambiables, piloto a pie con implantes visibles, Ray Tracing híbrido en GPU, escalado temporal TSR/DLSS y menú minimalista.

---

## Inicio rápido en Windows 11 (RTX 3060 Mobile)

### 1. Requisitos previos
- **Rust** (`rustup`): https://rustup.rs/
- **Visual Studio Build Tools** (componente *"Desarrollo de escritorio con C++"*, requerido por Rust en Windows).
- Drivers **NVIDIA Game Ready / Studio** actualizados.

### 2. Clonar y ejecutar
```powershell
git clone https://github.com/AgentDavid/estela-de-ceniza.git
cd estela-de-ceniza
.\run_windows_rtx.bat
```
O directamente con Cargo:
```powershell
$env:WGPU_BACKEND="vulkan"
$env:WGPU_POWER_PREF="high"
cargo run --release
```

> El binario exporta automáticamente `NvOptimusEnablement = 1` y `AmdPowerXpressRequestHighPerformance = 1`, forzando a Windows 11 a ejecutar el motor en la **RTX 3060 Laptop GPU** en lugar de la gráfica integrada.

---

## Las 5 Naves Jugables (Puerto Corona, Pads 1–5)

Todas están estacionadas alrededor de la ciudadela al iniciar. Puedes **caminar hasta ellas y subir con `[E]`**, o cambiar al instante con **`[1]`–`[5]`**:

| Tecla | Nave | Clase | Características |
| :---: | :--- | :--- | :--- |
| **`1`** | **Vencejo-IV** | Interceptor Chatarrero | Equilibrada, turbinas dobles con tuberías de cobre, alas en gaviota |
| **`2`** | **Garza Blanca** | Explorador Cartográfico | Acabado **cromo espejo** (luce reflejos RTX en tiempo real), mayor planeo |
| **`3`** | **Zorro Viejo** | Corredor Asimétrico | Casco pesado tipo platillo, cabina lateral, bodega de **40 ranuras** |
| **`4`** | **Mantis de Tartarus** | Extractor Industrial | 4 propulsores VTOL, pinzas magnéticas y extracción **×2.0** |
| **`5`** | **Espectro Solar** | Interceptor del Directorio | Obsidiana y plasma carmesí, máxima velocidad y agilidad |

---

## Mundo Abierto (20 × 20 km · 0–3,800 m de altitud)

- **Puerto Corona (Centro):** Ciudadela vertical con 5 plataformas octogonales de aterrizaje y torre de radar giratoria.
- **Fosa del Coloso (Este):** Esqueleto gigante de acorazado caído con túnel de turbina de 80 m volable por dentro.
- **Agujas de Sámara (Sobre el mar de nubes, 550–950 m):** Monolitos antiguos y anillos dorados que recargan impulso y combustible al atravesarlos.
- **Estación Anular y Cinturón de Brea (Órbita, 1,900–3,000 m):** Transición continua de atmósfera a espacio profundo con gigante gaseoso anillado, asteroides rotatorios y cristales extraíbles.

---

## Controles

| Acción | Tecla / Ratón |
| :--- | :--- |
| Acelerar / Frenar (o caminar) | `W` / `S` |
| Alabeo (o movimiento lateral a pie) | `A` / `D` |
| Dirección de nave / cámara | Ratón (o flechas `↑ ↓ ← →`) |
| Impulso vertical VTOL / Saltar / Jetpack | `Espacio` / `Ctrl` |
| Postquemador (*Afterburner*) / Correr | `Shift` |
| Extraer recursos (láser minero) | `Click Izq` o `F` |
| Cámara libre orbital | Mantener `Click Der` o `Alt` |
| Aterrizar / Bajar / Abordar nave | `E` |
| Cambiar distancia de cámara | `C` |
| Cambiar nave rápidamente | `1` – `5` |
| Abrir/cerrar **Menú Minimalista** | `TAB` |
| Mostrar/ocultar pill de GPU/FPS | `F1` |
| Ciclar **Ray Tracing** (`Off` / `Medio` / `Ultra RTX`) | `F2` |
| Ciclar **DLSS / TSR** (`100%` / `67%` / `58%` / `50%` / `33%`) | `F3` |
| Liberar / bloquear cursor | `Esc` |

---

## Interfaz Minimalista (`TAB`)

- **INVENTARIO:** Recursos recolectados, barra de bodega, recarga de combustible, reparación y síntesis de puntos de habilidad.
- **HABILIDADES:** 4 atributos directos (`Vuelo`, `Pulso`, `Sombra`, `Chispa`, Nv. 1–10) con bonos reales sobre la física de vuelo y minería.
- **MODIFICACIONES DE CUERPO:** 4 ranuras (`Visor`, `Torso`, `Brazos`, `Piernas`) con 3 implantes cada una que **se reflejan visualmente en el piloto** y cambian mecánicas (marcadores HUD de escaneo, radio magnético ×3, enlace neural +25% giro, botas jetpack).

---

## GPU Ray Tracing y Escalado TSR / DLSS

1. **Ray Tracing Híbrido (`src/render/shaders/scene_rt.wgsl`):**
   - `Off`: PBR Cook-Torrance GGX puro + reflejo atmosférico analítico.
   - `Medio`: **Sombras trazadas por rayos (RT Shadows)** + **RTAO** (2 rayos).
   - `Ultra RTX` *(default en GPUs RTX)*: **Sombras suaves RT (2 muestras)** + **Reflejos trazados por rayos en tiempo real** sobre cascos cromados/metálicos y estructuras + **RTAO**.
2. **TSR Nativo + Puente Dinámico DLSS (`src/render/shaders/tsr_upscale.wgsl` & `dlss_bridge.rs`):**
   - Ejecuta *jitter* subpíxel **Halton(2,3)** de 16 fases, vectores de movimiento por píxel (`Rgba16Float`), reproyección temporal con *variance clamping* YCoCg 3×3 y nitidez RCAS.
   - **Nota sobre `nvngx_dlss.dll`:** Por licencia de NVIDIA no se redistribuye el DLL propietario en el repo. Si deseas activar la detección NGX local, coloca tu propio `nvngx_dlss.dll` en `./dlss/`. Si no está presente, el motor usa automáticamente su **TSR nativo en GPU** sin errores.

---

## Futura Portabilidad a Android

La arquitectura ya está lista para escalar a móvil:
- Backend **Vulkan** estándar vía `wgpu` (zero dependencias C exclusivas de Windows).
- Controles abstractos separando `update_gameplay` de los eventos de entrada (fácilmente enlazables a joysticks táctiles).
- Menús `egui` minimalistas con botones grandes de una sola columna/cuadrícula pensados para pulgar.
- Para compilar a Android más adelante: añadir `android-game-activity` en `winit` y compilar con `cargo-ndk`.

---

## Validación y Tests

```powershell
cargo test
```
Incluye validación automática de los 3 shaders WGSL con `naga`, verificación de alineación a 16 bytes de los structs GPU, comprobación de triángulos/normales de las 5 naves, generación del mundo abierto y matemática de resolución TSR/DLSS.

## Licencia
MIT
