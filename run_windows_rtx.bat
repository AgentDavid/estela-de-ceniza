@echo off
setlocal
title Estela de Ceniza - Motor Open-World (NVIDIA RTX 3060 Mobile)

echo ============================================================
echo   ESTELA DE CENIZA - Engine MVP (Vulkan / GPU RT / TSR-DLSS)
echo ============================================================
echo.

where cargo >nul 2>nul
if %ERRORLEVEL% NEQ 0 (
    echo [ERROR] Rust/Cargo no esta instalado o no esta en el PATH.
    echo Instala Rust desde https://rustup.rs/ y reinicia la terminal.
    pause
    exit /b 1
)

for /f "tokens=*" %%v in ('cargo --version') do echo [OK] %%v

REM Forzar Vulkan y GPU discreta de alto rendimiento (RTX 3060 Laptop GPU)
set WGPU_BACKEND=vulkan
set WGPU_POWER_PREF=high
set RUST_LOG=info

if not exist "dlss\nvngx_dlss.dll" if not exist "third_party\dlss\nvngx_dlss.dll" (
    echo [INFO] nvngx_dlss.dll no detectado. Se usara el escalador temporal TSR nativo en GPU.
    echo        ^(Opcional: coloca nvngx_dlss.dll en .\dlss\ para habilitar el puente NGX/DLSS^)
) else (
    echo [OK] nvngx_dlss.dll detectado en disco.
)

echo.
echo [INFO] Compilando y ejecutando en modo Release optimizado...
echo        ^(La primera compilacion tarda unos 1-3 minutos^)
echo.

cargo run --release
if %ERRORLEVEL% NEQ 0 (
    echo.
    echo [WARN] Fallo con Vulkan, intentando respaldo con DirectX 12...
    set WGPU_BACKEND=dx12
    cargo run --release
)

pause
